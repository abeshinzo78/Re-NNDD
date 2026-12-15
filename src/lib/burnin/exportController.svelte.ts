import { open as shellOpen } from '@tauri-apps/plugin-shell';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { dtoToPlayerComment, loadSnapshotComments, runBurnInExport } from '$lib/api';
import { filterComments, listNgRules } from '$lib/stores/ngRules';
import { parseClipTime, validateBurnInRange, type CommentMode } from './core';

export const BURN_IN_WIDTH_PRESETS = [
  { label: '元動画準拠', value: null },
  { label: '1920×1080', value: 1920 },
  { label: '1280×720', value: 1280 },
  { label: '1024×576', value: 1024 },
  { label: '854×480', value: 854 },
  { label: '640×360', value: 640 },
];

export const BURN_IN_FPS_PRESETS = [24, 29.97, 30, 59.94, 60];

export const BURN_IN_MODES: { value: CommentMode; label: string }[] = [
  { value: 'default', label: '自動 (投稿日時で切り替え)' },
  { value: 'html5', label: 'HTML5 互換' },
  { value: 'flash', label: 'Flash 風' },
];

export class BurnInExportController {
  open = $state(false);
  running = $state(false);
  percent = $state(0);
  phase = $state<'render' | 'encode' | null>(null);
  message = $state<string | null>(null);
  resultPath = $state<string | null>(null);
  fontScale = $state(1.0);
  opacity = $state(1.0);
  width = $state<number | null>(null);
  fps = $state(30);
  outputDir = $state<string | null>(null);
  mode = $state<CommentMode>('default');
  keepCA = $state(false);
  showCollision = $state(false);
  showCommentCount = $state(false);
  clipStart = $state('');
  clipEnd = $state('');
  includeOwner = $state(true);
  applyNg = $state(false);
  #abort: AbortController | null = null;

  async pickOutputDir() {
    try {
      const selected = await openDialog({ directory: true, multiple: false });
      if (typeof selected === 'string') this.outputDir = selected;
    } catch {
      // user cancelled
    }
  }

  async start(videoId: string, snapshotId: number | null, durationSec = 0) {
    if (this.running) return;
    if (snapshotId == null) {
      this.message = '焼き込むスナップショットを選択してください';
      return;
    }
    const startSec = parseClipTime(this.clipStart);
    const endSec = parseClipTime(this.clipEnd);
    const invalid = validateBurnInRange(this.fps, durationSec, { startSec, endSec });
    if (invalid) {
      this.message = invalid;
      return;
    }
    this.running = true;
    this.percent = 0;
    this.phase = 'render';
    this.message = null;
    this.resultPath = null;
    const abort = new AbortController();
    this.#abort = abort;
    try {
      const dto = await loadSnapshotComments(snapshotId);
      let snapComments = dto.map(dtoToPlayerComment);
      if (!this.includeOwner) snapComments = snapComments.filter((c) => !c.isOwner);
      if (this.applyNg) snapComments = filterComments(listNgRules(), snapComments);
      if (snapComments.length === 0) {
        throw new Error('焼き込むコメントがありません');
      }
      const res = await runBurnInExport({
        videoId,
        comments: snapComments,
        fontScale: this.fontScale,
        opacity: this.opacity,
        width: this.width ?? undefined,
        fps: this.fps,
        outputDir: this.outputDir ?? undefined,
        mode: this.mode,
        keepCA: this.keepCA,
        showCollision: this.showCollision,
        showCommentCount: this.showCommentCount,
        startSec,
        endSec,
        onProgress: (rendered, total, phase) => {
          this.phase = phase;
          if (phase === 'render') {
            this.percent = total > 0 ? (rendered / total) * 0.97 : 0;
          } else {
            this.percent = 0.99;
          }
        },
        signal: abort.signal,
      });
      this.percent = 1;
      this.phase = null;
      this.resultPath = res.outputPath;
      this.message = `完了: ${res.commentCount} 件を ${res.width}×${res.height} で焼き込みました`;
    } catch (e) {
      if (this.#abort?.signal.aborted) {
        this.message = 'キャンセルしました';
      } else {
        this.message = `焼き込み失敗: ${e}`;
      }
    } finally {
      this.running = false;
      this.phase = null;
      this.#abort = null;
    }
  }

  cancel() {
    this.#abort?.abort();
  }

  async revealResult() {
    if (!this.resultPath) return;
    try {
      const dir = this.resultPath.replace(/[\\/][^\\/]*$/, '');
      await shellOpen(dir);
    } catch (e) {
      this.message = `フォルダを開けません: ${e}`;
    }
  }
}
