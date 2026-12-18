<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { getAppInfo, type AppInfo } from '$lib/api';
  import { formatBytes } from '$lib/format';
  import {
    get,
    getRawSetting,
    isLoaded,
    loadSettings,
    resetSetting,
    setSetting,
    type SettingDef,
    type SettingKey,
  } from '$lib/stores/settings.svelte';
  import { pluginSettingDefs } from '$lib/plugins/registry';
  import { AccountController } from '$lib/settings/account.svelte';
  import { binarySourceLabel, YTDLP_PHASE_LABELS } from '$lib/settings/labels';
  import type { SettingsNotice } from '$lib/settings/notice';
  import { PluginManager } from '$lib/settings/pluginManager.svelte';
  import { defsForSection, selectedOptionValue, SETTINGS_SECTIONS } from '$lib/settings/sections';
  import { YtdlpUpdater } from '$lib/settings/ytdlpUpdater.svelte';

  let message = $state<SettingsNotice | null>(null);

  const auth = new AccountController((notice) => (message = notice));

  let appInfo = $state<AppInfo | null>(null);

  async function refreshAppInfo() {
    try {
      appInfo = await getAppInfo();
    } catch (e) {
      console.warn('app info', e);
    }
  }

  const plugins = new PluginManager();
  const ytdlp = new YtdlpUpdater(refreshAppInfo);

  onMount(async () => {
    try {
      await loadSettings();
    } catch (e) {
      message = { kind: 'error', text: `設定の読み込みに失敗しました: ${e}` };
    }
    void auth.refresh();
    void refreshAppInfo();
    void plugins.refresh();
  });

  async function onSettingChange(key: SettingKey, value: unknown) {
    try {
      await setSetting(key, value);
    } catch (e) {
      message = { kind: 'error', text: `保存失敗: ${e}` };
    }
  }

  async function onSettingReset(key: SettingKey) {
    try {
      await resetSetting(key);
    } catch (e) {
      message = { kind: 'error', text: `リセット失敗: ${e}` };
    }
  }

  function isOverridden(def: SettingDef<unknown>): boolean {
    return get(def.key as SettingKey) !== def.default;
  }

  onDestroy(() => ytdlp.stopPolling());
</script>

<section class="page">
  <h2>設定</h2>

  {#if message}
    <div class="msg {message.kind}">{message.text}</div>
  {/if}

  {#if !isLoaded()}
    <p class="muted">設定を読み込み中…</p>
  {:else}
    {#each SETTINGS_SECTIONS as section (section.id)}
      <div class="card">
        <header>
          <h3>{section.label}</h3>
          {#if section.description}<p class="hint">{section.description}</p>{/if}
        </header>
        {#if section.id === 'plugins'}
          {#if plugins.message}
            <div class="msg {plugins.message.kind}" style="margin-bottom:12px">
              {plugins.message.text}
            </div>
          {/if}
          <div class="plugin-toolbar">
            <button type="button" class="primary" onclick={() => plugins.installFromZip()}>
              ZIP からインストール
            </button>
            <button type="button" class="link" onclick={() => plugins.refresh()}>再読み込み</button>
          </div>

          {#if !plugins.loaded}
            <p class="muted">プラグイン一覧を読み込み中…</p>
          {:else if plugins.list.length === 0}
            <p class="muted">インストール済みプラグインはありません。</p>
          {:else}
            <ul class="plugin-list">
              {#each plugins.list as p (p.pluginId)}
                <li class="plugin-row" class:enabled={p.enabled}>
                  <div class="plugin-main">
                    <div class="plugin-name">
                      {p.name}
                      <span class="plugin-version">v{p.version}</span>
                    </div>
                    <div class="plugin-id"><code>{p.pluginId}</code></div>
                    {#if p.description}<div class="plugin-desc hint">{p.description}</div>{/if}
                    {#if p.permissions.length > 0}
                      <div class="plugin-perms">
                        {#each p.permissions as perm (perm)}
                          <span class="perm-chip">{perm}</span>
                        {/each}
                      </div>
                    {/if}
                    {#if p.author || p.homepage}
                      <div class="plugin-meta hint">
                        {#if p.author}<span>{p.author}</span>{/if}
                        {#if p.homepage}
                          <a href={p.homepage} target="_blank" rel="noreferrer noopener"
                            >{p.homepage}</a
                          >
                        {/if}
                      </div>
                    {/if}
                  </div>
                  <div class="plugin-actions">
                    <label class="switch" title={p.enabled ? '無効化' : '有効化'}>
                      <input
                        type="checkbox"
                        checked={p.enabled}
                        disabled={plugins.busyId === p.pluginId}
                        onchange={(e) =>
                          plugins.toggle(p, (e.currentTarget as HTMLInputElement).checked)}
                      />
                      <span class="switch-thumb"></span>
                    </label>
                    <button
                      type="button"
                      class="link danger"
                      disabled={plugins.busyId === p.pluginId}
                      onclick={() => plugins.uninstall(p)}
                    >
                      アンインストール
                    </button>
                  </div>
                </li>
              {/each}
            </ul>
          {/if}

          {#if pluginSettingDefs().length > 0}
            <div class="plugin-settings" style="margin-top:16px">
              <h4 class="hint" style="margin:0 0 8px">プラグインが追加した設定</h4>
              <div class="settings-list">
                {#each pluginSettingDefs() as pdef (pdef.key)}
                  {@const raw = getRawSetting(pdef.key)}
                  {@const hasValue = raw !== undefined}
                  <div class="setting-row" class:overridden={hasValue}>
                    <div class="setting-label">
                      <label for={`pset-${pdef.key}`}>{pdef.label}</label>
                      {#if pdef.description}<div class="hint">{pdef.description}</div>{/if}
                      <div class="hint"><code>{pdef.key}</code></div>
                    </div>
                    <div class="setting-control">
                      {#if pdef.kind === 'bool'}
                        {@const cur = hasValue ? raw === 'true' : !!pdef.default}
                        <label class="switch">
                          <input
                            id={`pset-${pdef.key}`}
                            type="checkbox"
                            checked={cur}
                            onchange={(e) =>
                              plugins.changeSetting(
                                pdef.key,
                                (e.currentTarget as HTMLInputElement).checked ? 'true' : 'false',
                              )}
                          />
                          <span class="switch-thumb"></span>
                        </label>
                      {:else if pdef.kind === 'number'}
                        {@const curRaw = hasValue ? raw : String(pdef.default ?? 0)}
                        <input
                          id={`pset-${pdef.key}`}
                          type="number"
                          min={pdef.min}
                          max={pdef.max}
                          step={pdef.step}
                          value={curRaw}
                          onchange={(e) => {
                            const v = Number((e.currentTarget as HTMLInputElement).value);
                            if (Number.isFinite(v)) plugins.changeSetting(pdef.key, String(v));
                          }}
                        />
                      {:else if pdef.kind === 'select' && pdef.options}
                        {@const curStr = selectedOptionValue(
                          pdef,
                          hasValue ? raw! : (pdef.default ?? ''),
                        )}
                        <select
                          id={`pset-${pdef.key}`}
                          value={curStr}
                          onchange={(e) =>
                            plugins.changeSetting(
                              pdef.key,
                              (e.currentTarget as HTMLSelectElement).value,
                            )}
                        >
                          {#each pdef.options as opt (opt.value)}
                            <option value={opt.value}>{opt.label}</option>
                          {/each}
                        </select>
                      {:else}
                        {@const curStr = hasValue ? raw! : String(pdef.default ?? '')}
                        <input
                          id={`pset-${pdef.key}`}
                          type="text"
                          value={curStr}
                          onchange={(e) =>
                            plugins.changeSetting(
                              pdef.key,
                              (e.currentTarget as HTMLInputElement).value,
                            )}
                        />
                      {/if}
                      {#if hasValue}
                        <button
                          type="button"
                          class="reset-btn"
                          title="既定値に戻す"
                          onclick={() => plugins.resetSetting(pdef.key)}>↺</button
                        >
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            </div>
          {/if}

          <p class="hint" style="margin-top:16px">
            <strong>注意:</strong> プラグインはアプリと同じ権限でレンダラ realm 内で動作します。 信頼できる提供元のプラグインのみインストールしてください。
            プラグイン機構を完全に停止したい場合は「高度な設定」→「プラグイン機構を有効にする」を OFF
            にしてください (再起動で反映)。
          </p>
        {:else}
          <div class="settings-list">
            {#each defsForSection(section.id) as def_raw (def_raw.key)}
              {@const def = def_raw as SettingDef<unknown>}
              {@const k = def.key as SettingKey}
              {@const cur = get(k)}
              <div class="setting-row" class:overridden={isOverridden(def)}>
                <div class="setting-label">
                  <label for={`set-${def.key}`}>{def.label}</label>
                  {#if def.description}<div class="hint">{def.description}</div>{/if}
                </div>
                <div class="setting-control">
                  {#if def.kind === 'bool'}
                    <label class="switch">
                      <input
                        id={`set-${def.key}`}
                        type="checkbox"
                        checked={cur as boolean}
                        onchange={(e) =>
                          onSettingChange(k, (e.currentTarget as HTMLInputElement).checked)}
                      />
                      <span class="switch-thumb"></span>
                    </label>
                  {:else if def.kind === 'number'}
                    <input
                      id={`set-${def.key}`}
                      type="number"
                      min={def.min}
                      max={def.max}
                      step={def.step}
                      value={cur as number}
                      onchange={(e) => {
                        const v = Number((e.currentTarget as HTMLInputElement).value);
                        if (Number.isFinite(v)) onSettingChange(k, v);
                      }}
                    />
                  {:else if def.kind === 'select' && def.options}
                    <select
                      id={`set-${def.key}`}
                      value={selectedOptionValue(def, cur)}
                      onchange={(e) =>
                        onSettingChange(k, (e.currentTarget as HTMLSelectElement).value)}
                    >
                      {#each def.options as opt (opt.value)}
                        <option value={opt.value}>{opt.label}</option>
                      {/each}
                    </select>
                  {:else}
                    <input
                      id={`set-${def.key}`}
                      type="text"
                      value={String(cur)}
                      onchange={(e) =>
                        onSettingChange(k, (e.currentTarget as HTMLInputElement).value)}
                    />
                  {/if}
                  {#if isOverridden(def)}
                    <button
                      type="button"
                      class="reset-btn"
                      title="既定値に戻す"
                      onclick={() => onSettingReset(k)}>↺</button
                    >
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  {/if}

  <div class="card">
    <header>
      <h3>アカウント</h3>
      <p class="hint">ログインしないと公開動画のみ再生可能（プレミアム限定など不可）。</p>
    </header>
    <div class="status">
      <span class="dot" class:on={auth.accountValid}></span>
      <span class={auth.accountValid ? 'ok' : 'muted'}>{auth.accountText}</span>
      {#if auth.loggedIn}
        <button
          class="link"
          type="button"
          onclick={() => auth.refreshAccount()}
          disabled={auth.pending || auth.checking}
        >
          再確認
        </button>
        <button
          class="link danger"
          type="button"
          onclick={() => auth.logout()}
          disabled={auth.pending}
        >
          ログアウト
        </button>
      {/if}
    </div>

    <div class="actions browser-login">
      <button
        type="button"
        class="primary"
        onclick={() => auth.loginWithBrowser()}
        disabled={auth.pending || auth.loginWindowOpen}
      >
        {auth.loginWindowOpen ? 'ログイン用ウィンドウで操作してください…' : 'ブラウザでログイン'}
      </button>
    </div>
    <p class="hint">
      ニコニコのログインページを別ウィンドウで開きます。二段階認証や外部アカウントでのログインもそのまま使えます。
      ログインが済むとウィンドウは自動で閉じます。
    </p>

    <details>
      <summary>メールアドレスとパスワードでログイン (旧方式)</summary>
      <p class="hint">
        niconico のログイン方式が変わったため、現在はこの方法ではログインできないことがあります。
        その場合は「ブラウザでログイン」を使ってください。
      </p>
      <form onsubmit={(e) => auth.loginWithPassword(e)} class="login-form">
        <label>
          メールアドレス / 電話番号
          <input
            type="email"
            bind:value={auth.email}
            autocomplete="username"
            placeholder="example@example.com"
          />
        </label>
        <label>
          パスワード
          <input type="password" bind:value={auth.password} autocomplete="current-password" />
        </label>
        <div class="actions">
          <button
            type="submit"
            class="primary"
            disabled={auth.pending || !auth.email || !auth.password}
          >
            {auth.pending ? 'ログイン中…' : 'ログイン'}
          </button>
        </div>
      </form>

      {#if auth.mfaRequired}
        {#if auth.mfaSession}
          <form onsubmit={(e) => auth.submitMfa(e)} class="mfa-form">
            <label>
              二段階認証コード
              <input
                type="text"
                inputmode="numeric"
                maxlength="6"
                bind:value={auth.otpCode}
                autocomplete="one-time-code"
                placeholder="000000"
              />
            </label>
            <div class="actions">
              <button
                type="submit"
                class="primary"
                disabled={auth.pending || auth.otpCode.length < 6}
              >
                {auth.pending ? '確認中…' : '認証'}
              </button>
            </div>
          </form>
        {:else}
          <p
            class="hint"
            style="padding:12px;border:1px solid var(--theme-border-strong);border-radius:8px"
          >
            MFA セッションを取得できませんでした。「ブラウザでログイン」か、下の「Cookie
            を直接入力」から
            <code>user_session</code> を貼り付けてください。
          </p>
        {/if}
      {/if}
    </details>

    <details>
      <summary>user_session Cookie を直接入力</summary>
      <p class="hint">
        ブラウザでログイン → DevTools → Cookies → <code>user_session</code> の値をコピペ。
        <code>user_session=…</code> の形や Cookie ヘッダー丸ごとでも構いません。
      </p>
      <form onsubmit={(e) => auth.submitCookie(e)}>
        <input
          type="password"
          bind:value={auth.cookie}
          placeholder="xxxxxx..."
          autocomplete="off"
        />
        <div class="actions">
          <button type="submit" class="primary" disabled={auth.pending || !auth.cookie.trim()}>
            保存
          </button>
        </div>
      </form>
    </details>
  </div>

  <div class="card">
    <header>
      <h3>yt-dlp のアップデート</h3>
      <p class="hint">
        niconico の仕様変更に追従しているのは yt-dlp 側です。同梱版が古くなると
        ダウンロードが失敗し始めるので、アプリの更新を待たずにここから yt-dlp だけ
        入れ替えられます。インストール先は
        <code>&lt;データ保存場所&gt;/bin/</code> で、同梱版より優先して使われます。
      </p>
    </header>

    {#if ytdlp.message}
      <div class="msg {ytdlp.message.kind}">{ytdlp.message.text}</div>
    {/if}

    <dl class="info-grid">
      <dt>現在の版</dt>
      <dd>
        {#if ytdlp.check}
          {#if ytdlp.check.currentVersion}
            <span class="ok">{ytdlp.check.currentVersion}</span>
          {:else}
            <span class="error-text">未検出</span>
          {/if}
          <span class="src-badge src-{ytdlp.check.currentSource}"
            >{binarySourceLabel(ytdlp.check.currentSource)}</span
          >
          <code class="path-tiny">{ytdlp.check.currentPath}</code>
        {:else if appInfo}
          {#if appInfo.ytdlpAvailable}
            <span class="ok">{appInfo.ytdlpVersion ?? '検出'}</span>
          {:else}
            <span class="error-text">未検出</span>
          {/if}
          <span class="src-badge src-{appInfo.ytdlpSource}"
            >{binarySourceLabel(appInfo.ytdlpSource)}</span
          >
          <code class="path-tiny">{appInfo.ytdlpPath}</code>
        {:else}
          <span class="muted">取得中…</span>
        {/if}
      </dd>

      <dt>最新の版</dt>
      <dd>
        {#if ytdlp.check?.latestVersion}
          {ytdlp.check.latestVersion}
          {#if ytdlp.check.updateAvailable}
            <span class="src-badge src-not_found">更新あり</span>
          {:else}
            <span class="src-badge src-bundled">最新</span>
          {/if}
        {:else if ytdlp.latestKnownVersion}
          <span class="muted">{ytdlp.latestKnownVersion}（前回の確認結果）</span>
        {:else}
          <span class="muted">未確認</span>
        {/if}
      </dd>

      <dt>チャンネル</dt>
      <dd>
        {ytdlp.channel === 'nightly' ? '毎日ビルド (nightly)' : '安定版 (stable)'}
        <span class="path-tiny"> 「ダウンロード」セクションの設定で切り替えられます。 </span>
      </dd>

      <dt>最終確認</dt>
      <dd>
        {#if ytdlp.lastCheckedLabel}
          {ytdlp.lastCheckedLabel}
        {:else}
          <span class="muted">まだ確認していません</span>
        {/if}
      </dd>
    </dl>

    {#if ytdlp.check?.fallbackIsNewer}
      <div class="msg warn">
        同梱されている yt-dlp ({ytdlp.check.fallbackVersion}) の方が、アップデートで入れた版 ({ytdlp
          .check.currentVersion}) より新しくなっています。「同梱版に戻す」を
        押すと同梱版が使われるようになります。
      </div>
    {/if}

    {#if ytdlp.installing && ytdlp.progress}
      <div class="ytdlp-progress">
        <div class="ytdlp-progress-head">
          <span>{YTDLP_PHASE_LABELS[ytdlp.progress.phase] ?? ytdlp.progress.phase}</span>
          {#if ytdlp.progress.version}<span class="muted">{ytdlp.progress.version}</span>{/if}
        </div>
        {#if ytdlp.progress.phase === 'downloading'}
          <progress
            max={ytdlp.progress.totalBytes ?? undefined}
            value={ytdlp.progress.totalBytes ? ytdlp.progress.downloadedBytes : undefined}
          ></progress>
          <span class="path-tiny">
            {formatBytes(ytdlp.progress.downloadedBytes)}
            {#if ytdlp.progress.totalBytes}/ {formatBytes(ytdlp.progress.totalBytes)}{/if}
          </span>
        {/if}
      </div>
    {/if}

    <div class="actions">
      <button
        type="button"
        class="primary"
        onclick={() => ytdlp.refreshCheck()}
        disabled={ytdlp.checking || ytdlp.installing}
      >
        {ytdlp.checking ? '確認中…' : '更新を確認'}
      </button>
      <button
        type="button"
        class="primary"
        onclick={() => ytdlp.install()}
        disabled={ytdlp.installing || ytdlp.checking || !ytdlp.check?.updateAvailable}
      >
        {ytdlp.installing ? 'インストール中…' : '最新版をインストール'}
      </button>
      {#if ytdlp.check?.managedInstalled}
        <button
          type="button"
          class="link danger"
          onclick={() => ytdlp.removeManaged()}
          disabled={ytdlp.installing || ytdlp.checking}
        >
          同梱版に戻す
        </button>
      {/if}
    </div>

    {#if ytdlp.check?.releaseUrl}
      <p class="hint">
        リリースノート: <code>{ytdlp.check.releaseUrl}</code>
      </p>
    {/if}
  </div>

  <div class="card">
    <header>
      <h3>アプリ情報</h3>
      <p class="hint">アプリ化（パッケージ化）に必要な情報、依存ツールの状態など</p>
    </header>
    {#if appInfo}
      <dl class="info-grid">
        <dt>バージョン</dt>
        <dd>{appInfo.version}</dd>
        <dt>識別子</dt>
        <dd><code>{appInfo.identifier}</code></dd>
        <dt>データ保存場所</dt>
        <dd><code>{appInfo.dataDir}</code></dd>
        <dt>動画保存場所</dt>
        <dd><code>{appInfo.videosDir}</code></dd>
        <dt>DB 場所</dt>
        <dd><code>{appInfo.dbPath}</code></dd>
        <dt>ローカルサーバ</dt>
        <dd><code>http://127.0.0.1:{appInfo.localServerPort}/v/</code></dd>
        <dt>ライブラリ動画数</dt>
        <dd>{appInfo.libraryVideoCount} 本 ({formatBytes(appInfo.libraryVideosSizeBytes)})</dd>
        <dt>yt-dlp</dt>
        <dd>
          {#if appInfo.ytdlpAvailable}
            <span class="ok">✓ {appInfo.ytdlpVersion ?? '検出'}</span>
            <span class="src-badge src-{appInfo.ytdlpSource}"
              >{binarySourceLabel(appInfo.ytdlpSource)}</span
            >
            <code class="path-tiny">{appInfo.ytdlpPath}</code>
          {:else}
            <span class="error-text">× 未検出 — DL に必要</span>
          {/if}
        </dd>
        <dt>ffmpeg</dt>
        <dd>
          {#if appInfo.ffmpegAvailable}
            <span class="ok">✓ {appInfo.ffmpegVersion ?? '検出'}</span>
            <span class="src-badge src-{appInfo.ffmpegSource}"
              >{binarySourceLabel(appInfo.ffmpegSource)}</span
            >
            <code class="path-tiny">{appInfo.ffmpegPath}</code>
          {:else}
            <span class="error-text">× 未検出 — yt-dlp の merge に必要</span>
          {/if}
        </dd>
      </dl>
      <p class="hint">
        <strong>「アプリ単体で完結」を目指す場合:</strong>
        プロジェクト ルートで <code>npm run fetch-binaries</code> を 1 回実行すれば、 yt-dlp /
        ffmpeg の単体バイナリが <code>src-tauri/binaries/</code> に展開されて バンドルされます。<code
          >npm run tauri build</code
        >
        で生成される .deb / .app / .msi にはこのバイナリも入るので、ユーザは別途インストール不要になります。
        <br />開発中で system PATH のものを使いたい場合は
        <code>npm run fetch-binaries -- --system</code> でシステムのバイナリを使えます。
      </p>
    {:else}
      <p class="muted">取得中…</p>
    {/if}
  </div>
</section>

<style>
  .page {
    max-width: 900px;
  }
  h2 {
    margin-top: 0;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 15px;
  }
  .muted {
    color: var(--theme-text-muted);
  }
  .hint {
    color: var(--theme-text-muted);
    font-size: 12px;
    margin: 0;
    line-height: 1.5;
  }
  .ok {
    color: var(--theme-success-strong);
  }
  .error-text {
    color: var(--theme-danger-text);
  }
  .card {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 8px;
    padding: 14px 16px;
    margin-bottom: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .card header {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-bottom: 1px solid var(--theme-border);
    padding-bottom: 10px;
  }
  .settings-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .setting-row {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 16px;
    align-items: center;
    padding: 8px 0;
    border-bottom: 1px solid var(--theme-surface-3);
  }
  .setting-row:last-child {
    border-bottom: none;
  }
  .setting-row.overridden {
    background: linear-gradient(90deg, rgba(37, 99, 235, 0.05), transparent);
  }
  .setting-label label {
    color: var(--theme-text);
    font-size: 13px;
    cursor: pointer;
  }
  .setting-control {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
  .reset-btn {
    background: transparent;
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-accent-soft);
    width: 28px;
    height: 28px;
    border-radius: 50%;
    cursor: pointer;
    font-size: 12px;
    line-height: 1;
  }
  .reset-btn:hover {
    background: var(--theme-surface-3);
  }
  input[type='number'],
  input[type='text'],
  input[type='email'],
  input[type='password'],
  select {
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    min-width: 120px;
  }
  input:focus,
  select:focus {
    outline: none;
    border-color: var(--theme-border-focus);
  }
  .switch {
    position: relative;
    display: inline-block;
    width: 44px;
    height: 22px;
  }
  .switch input {
    opacity: 0;
    width: 0;
    height: 0;
  }
  .switch-thumb {
    position: absolute;
    inset: 0;
    background: var(--theme-border-strong);
    border-radius: 22px;
    transition: background 0.15s;
    cursor: pointer;
  }
  .switch-thumb::before {
    content: '';
    position: absolute;
    height: 16px;
    width: 16px;
    left: 3px;
    top: 3px;
    background: var(--theme-text-soft);
    border-radius: 50%;
    transition:
      transform 0.15s,
      background 0.15s;
  }
  .switch input:checked + .switch-thumb {
    background: var(--theme-accent);
  }
  .switch input:checked + .switch-thumb::before {
    transform: translateX(22px);
    background: var(--theme-surface-2);
  }

  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .dot {
    width: 10px;
    height: 10px;
    background: var(--theme-text-faint);
    border-radius: 999px;
  }
  .dot.on {
    background: var(--theme-success-strong);
  }
  .login-form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .mfa-form {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 8px;
    background: var(--theme-surface-2);
    margin-bottom: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    color: var(--theme-text-soft);
    gap: 4px;
  }
  .actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .primary {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    border-radius: 6px;
    padding: 8px 18px;
    font-size: 14px;
    cursor: pointer;
  }
  .primary:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .link {
    background: transparent;
    border: none;
    color: var(--theme-accent-soft);
    cursor: pointer;
    text-decoration: underline;
    font-size: 13px;
    padding: 0;
    margin-left: auto;
  }
  .status .link + .link {
    margin-left: 0;
  }
  .link.danger {
    color: var(--theme-danger-text);
  }
  details > summary {
    cursor: pointer;
    color: var(--theme-text-soft);
    font-size: 13px;
    user-select: none;
    padding: 4px 0;
  }
  .msg {
    border-radius: 6px;
    padding: 10px 12px;
    font-size: 13px;
    margin-bottom: 12px;
  }
  .msg.ok {
    background: var(--theme-success-bg-2);
    border: 1px solid var(--theme-success-border);
    color: var(--theme-success-text);
  }
  .msg.warn {
    background: var(--theme-warning-bg);
    border: 1px solid var(--theme-warning-border);
    color: var(--theme-warning-text);
  }
  .msg.error {
    background: var(--theme-danger-bg);
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
  }
  .info-grid {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 16px;
    margin: 0;
    font-size: 13px;
  }
  .info-grid dt {
    color: var(--theme-text-muted);
  }
  .info-grid dd {
    margin: 0;
    color: var(--theme-text);
    word-break: break-all;
  }
  .src-badge {
    display: inline-block;
    margin-left: 6px;
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 10px;
    font-weight: 500;
  }
  .src-bundled {
    background: var(--theme-success-bg);
    color: var(--theme-success-text);
    border: 1px solid var(--theme-success-border);
  }
  .src-managed {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    border: 1px solid var(--theme-accent-border);
  }
  .src-sidecar {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    border: 1px solid var(--theme-accent-border);
  }
  .src-system_path {
    background: var(--theme-warning-bg);
    color: var(--theme-warning-text);
    border: 1px solid var(--theme-warning-border);
  }
  .src-not_found {
    background: var(--theme-danger-bg);
    color: var(--theme-danger-text);
    border: 1px solid var(--theme-danger-border);
  }
  .path-tiny {
    display: block;
    font-size: 10px;
    margin-top: 4px;
    color: var(--theme-text-muted);
  }
  .ytdlp-progress {
    margin: 12px 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .ytdlp-progress-head {
    display: flex;
    gap: 8px;
    align-items: baseline;
    font-size: 13px;
  }
  .ytdlp-progress progress {
    width: 100%;
    height: 6px;
  }
  code {
    background: var(--theme-bg);
    border: 1px solid var(--theme-border);
    border-radius: 3px;
    padding: 0 4px;
    font-size: 12px;
  }
  .plugin-toolbar {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-bottom: 12px;
  }
  .plugin-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .plugin-row {
    display: flex;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--theme-border);
    border-radius: 8px;
    background: var(--theme-surface-3);
  }
  .plugin-row.enabled {
    border-color: var(--theme-success-border);
  }
  .plugin-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .plugin-name {
    font-weight: 600;
    color: var(--theme-text);
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .plugin-version {
    font-size: 12px;
    color: var(--theme-text-muted);
    font-weight: 400;
  }
  .plugin-id {
    font-size: 12px;
    color: var(--theme-text-muted);
  }
  .plugin-desc {
    font-size: 13px;
  }
  .plugin-perms {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .perm-chip {
    background: var(--theme-chip-bg);
    color: var(--theme-chip-text);
    border-radius: 999px;
    font-size: 11px;
    padding: 2px 8px;
  }
  .plugin-meta {
    display: flex;
    gap: 8px;
    font-size: 12px;
  }
  .plugin-actions {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    flex-shrink: 0;
  }
</style>
