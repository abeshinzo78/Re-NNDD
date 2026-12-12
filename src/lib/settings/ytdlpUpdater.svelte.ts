import {
  ytdlpCheckUpdate,
  ytdlpInstallUpdate,
  ytdlpRemoveManaged,
  ytdlpUpdateStatus,
  type YtdlpChannel,
  type YtdlpUpdateCheck,
  type YtdlpUpdateProgress,
} from '$lib/api';
import { formatBytes } from '$lib/format';
import { get, getRawSetting } from '$lib/stores/settings.svelte';
import { formatLastChecked } from './labels';
import type { SettingsNotice } from './notice';

/** 設定ページの「yt-dlp のアップデート」カードの状態と操作 */
export class YtdlpUpdater {
  check = $state<YtdlpUpdateCheck | null>(null);
  checking = $state(false);
  installing = $state(false);
  progress = $state<YtdlpUpdateProgress | null>(null);
  message = $state<SettingsNotice | null>(null);
  #pollTimer: ReturnType<typeof setInterval> | null = null;
  #onBinaryChanged: () => Promise<void>;

  channel = $derived(get('ytdlp.update_channel') as YtdlpChannel);

  latestKnownVersion = $derived(
    this.check?.latestVersion ?? getRawSetting('ytdlp.latest_known_version') ?? null,
  );
  lastCheckedLabel = $derived(
    formatLastChecked(
      this.check?.lastCheckedAt ?? Number(getRawSetting('ytdlp.last_checked_at') ?? NaN),
    ),
  );

  /** `onBinaryChanged` は使う yt-dlp が入れ替わった後に呼ばれる (アプリ情報の再取得用) */
  constructor(onBinaryChanged: () => Promise<void>) {
    this.#onBinaryChanged = onBinaryChanged;
  }

  stopPolling() {
    if (this.#pollTimer !== null) {
      clearInterval(this.#pollTimer);
      this.#pollTimer = null;
    }
  }

  async refreshCheck(options?: { quiet?: boolean }) {
    const quiet = options?.quiet ?? false;
    this.checking = true;
    if (!quiet) this.message = null;
    try {
      this.check = await ytdlpCheckUpdate(this.channel);
      if (quiet) return;
      if (this.check.error) {
        this.message = {
          kind: 'warn',
          text: `最新版を確認できませんでした: ${this.check.error}`,
        };
      } else if (this.check.updateAvailable) {
        this.message = {
          kind: 'warn',
          text: `新しい yt-dlp があります: ${this.check.latestVersion}`,
        };
      } else {
        this.message = { kind: 'ok', text: 'yt-dlp は最新です。' };
      }
    } catch (e) {
      this.message = { kind: 'error', text: `確認に失敗しました: ${e}` };
    } finally {
      this.checking = false;
    }
  }

  async install() {
    if (this.installing) return;
    this.installing = true;
    this.message = null;
    this.progress = {
      phase: 'checking',
      downloadedBytes: 0,
      totalBytes: null,
      version: null,
      message: null,
    };
    this.stopPolling();
    this.#pollTimer = setInterval(() => {
      void ytdlpUpdateStatus()
        .then((p) => {
          this.progress = p;
        })
        .catch(() => {});
    }, 500);
    try {
      const result = await ytdlpInstallUpdate(this.channel);
      await Promise.all([this.#onBinaryChanged(), this.refreshCheck({ quiet: true })]);
      this.message = {
        kind: 'ok',
        text:
          `yt-dlp ${result.version} をインストールしました ` +
          `(${formatBytes(result.bytes)}${result.sha256Verified ? ' / SHA-256 照合済' : ' / ハッシュ未照合'})`,
      };
    } catch (e) {
      this.message = { kind: 'error', text: `インストールに失敗しました: ${e}` };
    } finally {
      this.stopPolling();
      this.installing = false;
      this.progress = null;
    }
  }

  async removeManaged() {
    this.message = null;
    try {
      const removed = await ytdlpRemoveManaged();
      await Promise.all([this.#onBinaryChanged(), this.refreshCheck({ quiet: true })]);
      this.message = removed
        ? { kind: 'ok', text: 'アップデート版を削除し、同梱版に戻しました。' }
        : { kind: 'warn', text: '削除するアップデート版はありませんでした。' };
    } catch (e) {
      this.message = { kind: 'error', text: `削除に失敗しました: ${e}` };
    }
  }
}
