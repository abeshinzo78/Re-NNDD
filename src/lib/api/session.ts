import { invoke } from '@tauri-apps/api/core';

export async function saveSessionCookie(value: string): Promise<void> {
  await invoke('save_session_cookie', { value });
}

export async function clearSessionCookie(): Promise<void> {
  await invoke('clear_session_cookie');
}

export async function sessionCookieStatus(): Promise<boolean> {
  return invoke<boolean>('session_cookie_status');
}

export type LoginResult =
  | { kind: 'success' }
  | { kind: 'mfa'; mfaSession?: string }
  | { kind: 'invalid_credentials' }
  | { kind: 'unsupported'; message: string };

export async function loginPassword(email: string, password: string): Promise<LoginResult> {
  return invoke<LoginResult>('login_password', { email, password });
}

export async function loginMfa(mfaSession: string, oneTimePassword: string): Promise<LoginResult> {
  return invoke<LoginResult>('login_mfa', {
    mfaSession,
    oneTimePassword,
  });
}

export type AccountInfo = {
  id: string;
  nickname: string;
  isPremium: boolean;
  iconUrl?: string;
};

export type AccountState =
  | { state: 'logged_out' }
  | { state: 'valid'; account: AccountInfo }
  | { state: 'expired' }
  | { state: 'unknown'; message: string };

export async function getAccountState(): Promise<AccountState> {
  return invoke<AccountState>('get_account_state');
}

export type LoginWindowResult =
  | { kind: 'success'; account?: AccountInfo }
  | { kind: 'canceled' }
  | { kind: 'timed_out' };

export async function openLoginWindow(): Promise<LoginWindowResult> {
  return invoke<LoginWindowResult>('open_login_window');
}
