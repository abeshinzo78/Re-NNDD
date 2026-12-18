import { beforeEach, describe, expect, test, vi } from 'vitest';

const api = vi.hoisted(() => ({
  clearSessionCookie: vi.fn(),
  getAccountState: vi.fn(),
  loginMfa: vi.fn(),
  loginPassword: vi.fn(),
  openLoginWindow: vi.fn(),
  saveSessionCookie: vi.fn(),
  sessionCookieStatus: vi.fn(),
}));
vi.mock('$lib/api', () => api);

import { AccountController, summarizeLogin } from './account.svelte';
import type { SettingsNotice } from './notice';

function submitEvent(): Event {
  return { preventDefault: vi.fn() } as unknown as Event;
}

const account = { id: '1', nickname: 'テスト', isPremium: true };

let notices: (SettingsNotice | null)[];
let auth: AccountController;

beforeEach(() => {
  for (const fn of Object.values(api)) fn.mockReset();
  notices = [];
  auth = new AccountController((n) => notices.push(n));
});

describe('summarizeLogin', () => {
  test('maps login results to notices', () => {
    expect(summarizeLogin({ kind: 'success' })).toEqual({ kind: 'ok', text: 'ログインしました。' });
    expect(summarizeLogin({ kind: 'invalid_credentials' })).toEqual({
      kind: 'error',
      text: 'メールアドレスかパスワードが正しくありません。',
    });
    expect(summarizeLogin({ kind: 'unsupported', message: 'x' })).toEqual({
      kind: 'warn',
      text: 'x',
    });
  });
});

describe('AccountController', () => {
  test('refresh reports a valid session', async () => {
    api.sessionCookieStatus.mockResolvedValue(true);
    api.getAccountState.mockResolvedValue({ state: 'valid', account });
    expect(auth.accountText).toBe('未ログイン');
    await auth.refresh();
    await vi.waitFor(() => expect(auth.checking).toBe(false));
    expect(auth.loggedIn).toBe(true);
    expect(auth.accountValid).toBe(true);
    expect(auth.accountText).toBe('ログイン中: テスト（プレミアム会員）');
  });

  test('refresh without a session marks the account logged out', async () => {
    api.sessionCookieStatus.mockResolvedValue(false);
    await auth.refresh();
    expect(auth.account).toEqual({ state: 'logged_out' });
    expect(auth.accountValid).toBe(false);
    expect(api.getAccountState).not.toHaveBeenCalled();
  });

  test('a failing account check is shown as unknown', async () => {
    api.getAccountState.mockRejectedValue('network');
    auth.loggedIn = true;
    await auth.refreshAccount();
    expect(auth.accountText).toBe('ログイン状態を確認できませんでした (network)');
  });

  test('password login asking for MFA keeps the session for the code form', async () => {
    api.loginPassword.mockResolvedValue({ kind: 'mfa', mfaSession: 'mfa-1' });
    auth.email = 'a@example.com';
    auth.password = 'pw';
    const ev = submitEvent();
    await auth.loginWithPassword(ev);
    expect(ev.preventDefault).toHaveBeenCalled();
    expect(auth.mfaRequired).toBe(true);
    expect(auth.mfaSession).toBe('mfa-1');
    expect(auth.pending).toBe(false);
    expect(notices).toEqual([null, { kind: 'warn', text: '二段階認証コードを入力してください。' }]);
  });

  test('password login is skipped without credentials', async () => {
    await auth.loginWithPassword(submitEvent());
    expect(api.loginPassword).not.toHaveBeenCalled();
    expect(notices).toEqual([]);
  });

  test('successful MFA clears the form and refreshes the session', async () => {
    api.loginMfa.mockResolvedValue({ kind: 'success' });
    api.sessionCookieStatus.mockResolvedValue(true);
    api.getAccountState.mockResolvedValue({ state: 'valid', account });
    auth.mfaRequired = true;
    auth.mfaSession = 'mfa-1';
    auth.otpCode = ' 123456 ';
    auth.password = 'pw';
    await auth.submitMfa(submitEvent());
    expect(api.loginMfa).toHaveBeenCalledWith('mfa-1', '123456');
    expect(auth.mfaRequired).toBe(false);
    expect(auth.mfaSession).toBeNull();
    expect(auth.otpCode).toBe('');
    expect(auth.password).toBe('');
    expect(auth.loggedIn).toBe(true);
    expect(notices).toEqual([null, { kind: 'ok', text: 'ログインしました。' }]);
  });

  test('cookie login saves the trimmed cookie', async () => {
    api.saveSessionCookie.mockResolvedValue(undefined);
    api.sessionCookieStatus.mockResolvedValue(false);
    auth.cookie = '  abc  ';
    await auth.submitCookie(submitEvent());
    expect(api.saveSessionCookie).toHaveBeenCalledWith('abc');
    expect(auth.cookie).toBe('');
    expect(notices).toEqual([null, { kind: 'ok', text: 'Cookie を保存しました。' }]);
  });

  test('logout clears the inputs', async () => {
    api.clearSessionCookie.mockResolvedValue(undefined);
    api.sessionCookieStatus.mockResolvedValue(false);
    auth.email = 'a';
    auth.password = 'b';
    auth.cookie = 'c';
    await auth.logout();
    expect([auth.email, auth.password, auth.cookie]).toEqual(['', '', '']);
    expect(notices).toEqual([{ kind: 'ok', text: 'ログアウトしました。' }]);
  });

  test('a failed logout reports the error and shows the current login state', async () => {
    api.clearSessionCookie.mockRejectedValue('sqlite error: disk I/O error');
    api.sessionCookieStatus.mockResolvedValue(false);
    auth.loggedIn = true;
    await auth.logout();
    expect(auth.loggedIn).toBe(false);
    expect(auth.pending).toBe(false);
    expect(notices.at(-1)).toEqual({ kind: 'error', text: 'sqlite error: disk I/O error' });
  });

  test('an unreadable cookie paste keeps the input and shows the reason', async () => {
    api.saveSessionCookie.mockRejectedValue('user_session を読み取れませんでした');
    auth.cookie = 'nicosid=1';
    await auth.submitCookie(submitEvent());
    expect(auth.cookie).toBe('nicosid=1');
    expect(notices).toEqual([null, { kind: 'error', text: 'user_session を読み取れませんでした' }]);
    expect(api.sessionCookieStatus).not.toHaveBeenCalled();
  });

  test('browser login reports a cancelled window', async () => {
    api.openLoginWindow.mockResolvedValue({ kind: 'canceled' });
    api.sessionCookieStatus.mockResolvedValue(false);
    await auth.loginWithBrowser();
    expect(auth.loginWindowOpen).toBe(false);
    expect(notices).toEqual([
      null,
      { kind: 'warn', text: 'ログインせずにウィンドウが閉じられました。' },
    ]);
  });
});
