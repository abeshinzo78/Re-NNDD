import { invoke } from '@tauri-apps/api/core';

export const saveSessionCookie = async (value: string) =>
  void (await invoke('save_session_cookie', { value }));
export const clearSessionCookie = async () => void (await invoke('clear_session_cookie'));
export const sessionCookieStatus = async () => invoke<boolean>('session_cookie_status');

export type LoginResult =
  | { kind: 'success' }
  | { kind: 'mfa'; mfaSession?: string }
  | { kind: 'invalid_credentials' }
  | { kind: 'unsupported'; message: string };

export const loginPassword = async (email: string, password: string) =>
  invoke<LoginResult>('login_password', { email, password });
export const loginMfa = async (mfaSession: string, oneTimePassword: string) =>
  invoke<LoginResult>('login_mfa', { mfaSession, oneTimePassword });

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

export const getAccountState = async () => invoke<AccountState>('get_account_state');

export type LoginWindowResult =
  | { kind: 'success'; account?: AccountInfo }
  | { kind: 'canceled' }
  | { kind: 'timed_out' };

export const openLoginWindow = async () => invoke<LoginWindowResult>('open_login_window');
