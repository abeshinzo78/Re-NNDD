import {
  clearSessionCookie,
  getAccountState,
  loginMfa,
  loginPassword,
  openLoginWindow,
  saveSessionCookie,
  sessionCookieStatus,
  type AccountState,
  type LoginResult,
} from '$lib/api';
import type { SettingsNotice } from './notice';

export function summarizeLogin(result: LoginResult): SettingsNotice {
  switch (result.kind) {
    case 'success':
      return { kind: 'ok', text: 'ログインしました。' };
    case 'mfa':
      return {
        kind: 'warn',
        text: '二段階認証が有効なアカウントです。下の「Cookie を直接入力」で user_session を貼り付けてください。',
      };
    case 'invalid_credentials':
      return { kind: 'error', text: 'メールアドレスかパスワードが正しくありません。' };
    case 'unsupported':
      return { kind: 'warn', text: result.message };
  }
}

/** 設定ページの「アカウント」カードの状態とログイン操作 */
export class AccountController {
  loggedIn = $state(false);
  email = $state('');
  password = $state('');
  cookie = $state('');
  pending = $state(false);

  mfaRequired = $state(false);
  mfaSession = $state<string | null>(null);
  otpCode = $state('');

  account = $state<AccountState | null>(null);
  checking = $state(false);
  loginWindowOpen = $state(false);

  accountText = $derived.by(() => {
    if (!this.loggedIn) return '未ログイン';
    if (this.checking || !this.account) return 'ログイン状態を確認中…';
    switch (this.account.state) {
      case 'valid':
        return `ログイン中: ${this.account.account.nickname || this.account.account.id}${this.account.account.isPremium ? '（プレミアム会員）' : ''}`;
      case 'expired':
        return 'セッションの有効期限が切れています。ログインし直してください';
      case 'unknown':
        return `ログイン状態を確認できませんでした (${this.account.message})`;
      case 'logged_out':
        return '未ログイン';
    }
  });
  accountValid = $derived(this.loggedIn && this.account?.state === 'valid');

  #notify: (notice: SettingsNotice | null) => void;

  /** `notify` はページ上部のメッセージ欄を更新する */
  constructor(notify: (notice: SettingsNotice | null) => void) {
    this.#notify = notify;
  }

  async refreshAccount() {
    this.checking = true;
    try {
      this.account = await getAccountState();
    } catch (e) {
      this.account = { state: 'unknown', message: String(e) };
    } finally {
      this.checking = false;
    }
  }

  async refresh() {
    try {
      this.loggedIn = await sessionCookieStatus();
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    }
    if (this.loggedIn) {
      void this.refreshAccount();
    } else {
      this.account = { state: 'logged_out' };
    }
  }

  async loginWithBrowser() {
    this.loginWindowOpen = true;
    this.#notify(null);
    try {
      const result = await openLoginWindow();
      switch (result.kind) {
        case 'success':
          this.#notify({
            kind: 'ok',
            text: result.account
              ? `ログインしました (${result.account.nickname || result.account.id})。`
              : 'ログインしました。',
          });
          break;
        case 'canceled':
          this.#notify({ kind: 'warn', text: 'ログインせずにウィンドウが閉じられました。' });
          break;
        case 'timed_out':
          this.#notify({ kind: 'warn', text: '時間切れのためログイン用ウィンドウを閉じました。' });
          break;
      }
      await this.refresh();
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    } finally {
      this.loginWindowOpen = false;
    }
  }

  async loginWithPassword(event: Event) {
    event.preventDefault();
    if (!this.email || !this.password) return;
    this.pending = true;
    this.#notify(null);
    this.mfaRequired = false;
    try {
      const result = await loginPassword(this.email, this.password);
      if (result.kind === 'mfa') {
        this.mfaRequired = true;
        this.mfaSession = result.mfaSession ?? null;
        if (result.mfaSession) {
          this.#notify({ kind: 'warn', text: '二段階認証コードを入力してください。' });
        } else {
          this.#notify({
            kind: 'warn',
            text: '二段階認証が必要です。ブラウザでログインして user_session を貼り付けてください。',
          });
        }
      } else {
        this.#notify(summarizeLogin(result));
        if (result.kind === 'success') this.password = '';
        await this.refresh();
      }
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    } finally {
      this.pending = false;
    }
  }

  async submitMfa(event: Event) {
    event.preventDefault();
    if (!this.otpCode.trim() || !this.mfaSession) return;
    this.pending = true;
    this.#notify(null);
    try {
      const result = await loginMfa(this.mfaSession, this.otpCode.trim());
      if (result.kind === 'mfa') {
        this.#notify({ kind: 'error', text: '認証コードが正しくありません。再試行してください。' });
      } else {
        this.#notify(summarizeLogin(result));
        if (result.kind === 'success') {
          this.password = '';
          this.mfaRequired = false;
          this.mfaSession = null;
          this.otpCode = '';
        }
        await this.refresh();
      }
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    } finally {
      this.pending = false;
    }
  }

  async logout() {
    this.pending = true;
    try {
      await clearSessionCookie();
      this.#notify({ kind: 'ok', text: 'ログアウトしました。' });
      this.email = '';
      this.password = '';
      this.cookie = '';
      await this.refresh();
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    } finally {
      this.pending = false;
    }
  }

  async submitCookie(event: Event) {
    event.preventDefault();
    if (!this.cookie.trim()) return;
    this.pending = true;
    this.#notify(null);
    try {
      await saveSessionCookie(this.cookie.trim());
      this.#notify({ kind: 'ok', text: 'Cookie を保存しました。' });
      this.cookie = '';
      await this.refresh();
    } catch (e) {
      this.#notify({ kind: 'error', text: String(e) });
    } finally {
      this.pending = false;
    }
  }
}
