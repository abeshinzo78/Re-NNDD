import { beforeEach, describe, expect, test, vi } from 'vitest';
import type { YtdlpUpdateCheck } from '$lib/api';

const mocks = vi.hoisted(() => ({
  ytdlpCheckUpdate: vi.fn(),
  ytdlpInstallUpdate: vi.fn(),
  ytdlpRemoveManaged: vi.fn(),
  ytdlpUpdateStatus: vi.fn(),
  get: vi.fn(),
  getRawSetting: vi.fn(),
}));
vi.mock('$lib/api', () => ({
  ytdlpCheckUpdate: mocks.ytdlpCheckUpdate,
  ytdlpInstallUpdate: mocks.ytdlpInstallUpdate,
  ytdlpRemoveManaged: mocks.ytdlpRemoveManaged,
  ytdlpUpdateStatus: mocks.ytdlpUpdateStatus,
}));
vi.mock('$lib/stores/settings.svelte', () => ({
  get: mocks.get,
  getRawSetting: mocks.getRawSetting,
}));

import { YtdlpUpdater } from './ytdlpUpdater.svelte';

function check(over: Partial<YtdlpUpdateCheck> = {}): YtdlpUpdateCheck {
  return {
    currentVersion: '2025.01.01',
    latestVersion: '2025.02.01',
    updateAvailable: false,
    ...over,
  } as YtdlpUpdateCheck;
}

let onBinaryChanged: ReturnType<typeof vi.fn<() => Promise<void>>>;
let updater: YtdlpUpdater;

beforeEach(() => {
  for (const fn of Object.values(mocks)) fn.mockReset();
  mocks.get.mockReturnValue('stable');
  mocks.getRawSetting.mockReturnValue(undefined);
  onBinaryChanged = vi.fn(() => Promise.resolve());
  updater = new YtdlpUpdater(onBinaryChanged);
});

describe('YtdlpUpdater', () => {
  test('refreshCheck reports an available update', async () => {
    mocks.ytdlpCheckUpdate.mockResolvedValue(check({ updateAvailable: true }));
    await updater.refreshCheck();
    expect(mocks.ytdlpCheckUpdate).toHaveBeenCalledWith('stable');
    expect(updater.checking).toBe(false);
    expect(updater.message).toEqual({
      kind: 'warn',
      text: '新しい yt-dlp があります: 2025.02.01',
    });
    expect(updater.latestKnownVersion).toBe('2025.02.01');
  });

  test('refreshCheck reports an up-to-date binary and check errors', async () => {
    mocks.ytdlpCheckUpdate.mockResolvedValueOnce(check());
    await updater.refreshCheck();
    expect(updater.message).toEqual({ kind: 'ok', text: 'yt-dlp は最新です。' });
    mocks.ytdlpCheckUpdate.mockResolvedValueOnce(check({ error: 'offline' }));
    await updater.refreshCheck();
    expect(updater.message).toEqual({
      kind: 'warn',
      text: '最新版を確認できませんでした: offline',
    });
    mocks.ytdlpCheckUpdate.mockRejectedValueOnce('boom');
    await updater.refreshCheck();
    expect(updater.message).toEqual({ kind: 'error', text: '確認に失敗しました: boom' });
  });

  test('quiet refreshCheck keeps the current message', async () => {
    updater.message = { kind: 'ok', text: 'keep' };
    mocks.ytdlpCheckUpdate.mockResolvedValue(check({ updateAvailable: true }));
    await updater.refreshCheck({ quiet: true });
    expect(updater.message).toEqual({ kind: 'ok', text: 'keep' });
  });

  test('falls back to the stored last check', () => {
    mocks.getRawSetting.mockImplementation((key: string) =>
      key === 'ytdlp.latest_known_version' ? '2024.12.31' : undefined,
    );
    expect(updater.latestKnownVersion).toBe('2024.12.31');
    expect(updater.lastCheckedLabel).toBeNull();
  });

  test('install reports the installed version', async () => {
    mocks.ytdlpInstallUpdate.mockResolvedValue({
      version: '2025.02.01',
      bytes: 2 * 1024 * 1024,
      sha256Verified: true,
    });
    mocks.ytdlpCheckUpdate.mockResolvedValue(check());
    await updater.install();
    expect(onBinaryChanged).toHaveBeenCalled();
    expect(updater.installing).toBe(false);
    expect(updater.progress).toBeNull();
    expect(updater.message).toEqual({
      kind: 'ok',
      text: 'yt-dlp 2025.02.01 をインストールしました (2.0 MB / SHA-256 照合済)',
    });
  });

  test('install failure is reported', async () => {
    mocks.ytdlpInstallUpdate.mockRejectedValue('denied');
    await updater.install();
    expect(updater.installing).toBe(false);
    expect(updater.message).toEqual({ kind: 'error', text: 'インストールに失敗しました: denied' });
  });

  test('removeManaged reports whether anything was removed', async () => {
    mocks.ytdlpCheckUpdate.mockResolvedValue(check());
    mocks.ytdlpRemoveManaged.mockResolvedValueOnce(false);
    await updater.removeManaged();
    expect(updater.message).toEqual({
      kind: 'warn',
      text: '削除するアップデート版はありませんでした。',
    });
    mocks.ytdlpRemoveManaged.mockResolvedValueOnce(true);
    await updater.removeManaged();
    expect(updater.message).toEqual({
      kind: 'ok',
      text: 'アップデート版を削除し、同梱版に戻しました。',
    });
  });
});
