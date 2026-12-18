use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

struct RunningDownload {
    video_id: String,
    cancel: watch::Sender<bool>,
}

#[derive(Default)]
struct TaskState {
    running: HashMap<i64, RunningDownload>,
    other_uses: usize,
    swapping_binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartRefused {
    BinarySwap,
    SameVideo,
}

#[derive(Clone, Default)]
pub struct DownloadTasks {
    inner: Arc<Mutex<TaskState>>,
}

impl DownloadTasks {
    pub(crate) fn insert(
        &self,
        id: i64,
        video_id: &str,
        tx: watch::Sender<bool>,
    ) -> Result<(), StartRefused> {
        let Ok(mut state) = self.inner.lock() else {
            return Err(StartRefused::BinarySwap);
        };
        if state.swapping_binary {
            return Err(StartRefused::BinarySwap);
        }
        if state
            .running
            .iter()
            .any(|(other, task)| *other != id && task.video_id == video_id)
        {
            return Err(StartRefused::SameVideo);
        }
        let task = RunningDownload {
            video_id: video_id.to_string(),
            cancel: tx,
        };
        if let Some(old) = state.running.insert(id, task) {
            let _ = old.cancel.send(true);
        }
        Ok(())
    }

    pub(crate) fn cancel(&self, id: i64) {
        if let Ok(state) = self.inner.lock() {
            if let Some(task) = state.running.get(&id) {
                let _ = task.cancel.send(true);
            }
        }
    }

    pub(crate) fn remove(&self, id: i64) {
        if let Ok(mut state) = self.inner.lock() {
            state.running.remove(&id);
        }
    }

    pub fn try_use_ytdlp(&self) -> Option<YtdlpUseGuard> {
        let mut state = self.inner.lock().ok()?;
        if state.swapping_binary {
            return None;
        }
        state.other_uses += 1;
        Some(YtdlpUseGuard {
            tasks: self.clone(),
        })
    }

    pub fn try_begin_binary_swap(&self) -> Option<BinarySwapGuard> {
        let mut state = self.inner.lock().ok()?;
        if state.swapping_binary || !state.running.is_empty() || state.other_uses > 0 {
            return None;
        }
        state.swapping_binary = true;
        Some(BinarySwapGuard {
            tasks: self.clone(),
        })
    }
}

pub struct YtdlpUseGuard {
    tasks: DownloadTasks,
}

impl Drop for YtdlpUseGuard {
    fn drop(&mut self) {
        if let Ok(mut state) = self.tasks.inner.lock() {
            state.other_uses = state.other_uses.saturating_sub(1);
        }
    }
}

pub struct BinarySwapGuard {
    tasks: DownloadTasks,
}

impl Drop for BinarySwapGuard {
    fn drop(&mut self) {
        if let Ok(mut state) = self.tasks.inner.lock() {
            state.swapping_binary = false;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn dummy_tx() -> watch::Sender<bool> {
        watch::channel(false).0
    }

    #[test]
    fn binary_swap_is_exclusive_and_released_on_drop() {
        let tasks = DownloadTasks::default();
        let g = tasks.try_begin_binary_swap();
        assert!(g.is_some());
        assert!(
            tasks.try_begin_binary_swap().is_none(),
            "二重に差し替え権を取れてはいけない"
        );
        drop(g);
        assert!(
            tasks.try_begin_binary_swap().is_some(),
            "drop で解放されるべき"
        );
    }

    #[test]
    fn binary_swap_is_refused_while_a_download_runs() {
        let tasks = DownloadTasks::default();
        assert!(tasks.insert(1, "sm1", dummy_tx()).is_ok());
        assert!(
            tasks.try_begin_binary_swap().is_none(),
            "DL が走っている間は差し替えられない"
        );
        tasks.remove(1);
        assert!(
            tasks.try_begin_binary_swap().is_some(),
            "DL が終われば差し替えられる"
        );
    }

    #[test]
    fn downloads_are_refused_while_a_binary_swap_is_held() {
        let tasks = DownloadTasks::default();
        let guard = tasks.try_begin_binary_swap().unwrap();
        assert_eq!(
            tasks.insert(1, "sm1", dummy_tx()),
            Err(StartRefused::BinarySwap),
            "差し替え中に DL を通してはいけない"
        );
        drop(guard);
        assert!(tasks.insert(1, "sm1", dummy_tx()).is_ok(), "解放後は通る");
    }

    #[test]
    fn cancel_signals_but_keeps_the_entry_until_the_task_exits() {
        let tasks = DownloadTasks::default();
        let tx = dummy_tx();
        let mut watcher = tx.subscribe();
        assert!(tasks.insert(1, "sm1", tx).is_ok());

        tasks.cancel(1);
        assert!(*watcher.borrow_and_update());
        assert!(
            tasks.try_begin_binary_swap().is_none(),
            "キャンセル直後 (プロセスが生きている間) に差し替えてはいけない"
        );

        tasks.remove(1);
        assert!(tasks.try_begin_binary_swap().is_some());
    }

    #[test]
    fn cancel_of_an_unknown_id_is_a_noop() {
        let tasks = DownloadTasks::default();
        tasks.cancel(42);
        assert!(tasks.try_begin_binary_swap().is_some());
    }

    #[test]
    fn other_ytdlp_uses_block_a_binary_swap() {
        let tasks = DownloadTasks::default();
        let use_guard = tasks.try_use_ytdlp().unwrap();
        assert!(
            tasks.try_begin_binary_swap().is_none(),
            "キュー外の yt-dlp が走っている間は差し替えられない"
        );
        drop(use_guard);
        assert!(tasks.try_begin_binary_swap().is_some());
    }

    #[test]
    fn other_ytdlp_uses_are_refused_during_a_swap() {
        let tasks = DownloadTasks::default();
        let swap = tasks.try_begin_binary_swap().unwrap();
        assert!(
            tasks.try_use_ytdlp().is_none(),
            "差し替え中に yt-dlp を起動させてはいけない"
        );
        drop(swap);
        assert!(tasks.try_use_ytdlp().is_some());
    }

    #[test]
    fn other_ytdlp_uses_are_counted_not_flagged() {
        let tasks = DownloadTasks::default();
        let a = tasks.try_use_ytdlp().unwrap();
        let b = tasks.try_use_ytdlp().unwrap();
        drop(a);
        assert!(
            tasks.try_begin_binary_swap().is_none(),
            "まだ 1 つ走っている"
        );
        drop(b);
        assert!(tasks.try_begin_binary_swap().is_some());
    }

    #[test]
    fn reinserting_the_same_id_cancels_the_previous_task() {
        let tasks = DownloadTasks::default();
        let first = dummy_tx();
        let mut watcher = first.subscribe();
        assert!(tasks.insert(7, "sm7", first).is_ok());
        assert!(tasks.insert(7, "sm7", dummy_tx()).is_ok());
        assert!(*watcher.borrow_and_update());
    }

    #[test]
    fn the_same_video_cannot_run_in_two_jobs_at_once() {
        let tasks = DownloadTasks::default();
        assert!(tasks.insert(1, "sm9", dummy_tx()).is_ok());
        assert_eq!(
            tasks.insert(2, "sm9", dummy_tx()),
            Err(StartRefused::SameVideo)
        );
        assert!(tasks.insert(3, "sm10", dummy_tx()).is_ok());
        tasks.remove(1);
        assert!(tasks.insert(2, "sm9", dummy_tx()).is_ok());
    }
}
