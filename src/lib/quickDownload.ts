import { enqueueDownload, startDownload } from '$lib/api';

export type QuickDownloadResult =
  | { ok: true; queueId: number; message: string }
  | { ok: false; message: string };

export async function quickDownload(videoId: string): Promise<QuickDownloadResult> {
  const id = videoId.trim();
  if (!/^[A-Za-z0-9]+$/.test(id)) {
    return { ok: false, message: '動画 ID が不正です' };
  }
  try {
    const item = await enqueueDownload(id);
    try {
      await startDownload(item.id);
      return {
        ok: true,
        queueId: item.id,
        message: `${id} の DL を開始しました`,
      };
    } catch (e) {
      return {
        ok: false,
        message: `キュー追加は成功 / 起動失敗: ${e}`,
      };
    }
  } catch (e) {
    return {
      ok: false,
      message: `キュー追加失敗: ${e}`,
    };
  }
}
