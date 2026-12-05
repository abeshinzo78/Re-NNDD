export async function activate(ctx) {
  ctx.log.info('Hello, world!', ctx.manifest.version);

  ctx.ui.toast('Hello World プラグインが起動しました', 'ok');

  ctx.commands.register({
    id: 'hello.greet',
    title: 'Hello World: 挨拶を表示',
    hint: 'トーストで挨拶',
    keywords: ['hello', 'greet', 'こんにちは'],
    handler: () => {
      ctx.ui.toast('こんにちは!', 'info');
    },
  });

  ctx.items.addAction({
    label: 'Hello: ID を console に',
    handler: (hit) => {
      const id = hit?.contentId ?? hit?.videoId ?? '(unknown)';
      ctx.log.info('hit:', id);
      ctx.ui.toast(`console に ${id} を出力しました`, 'info');
    },
  });

  ctx.player.addAction({
    label: 'Hi',
    icon: '👋',
    key: 'g',
    handler: async () => {
      const state = ctx.player.getState();
      const at = Number.isFinite(state.currentTime) ? state.currentTime.toFixed(1) : '?';
      ctx.ui.toast(`現在 ${at}s を再生中`, 'info');
    },
  });

  ctx.pages.register('main', (el) => {
    const root = document.createElement('div');
    root.innerHTML = `
      <h2 style="margin-top:0">Hello World プラグイン</h2>
      <p>これは <code>ctx.pages.register("main", render)</code> で登録された
      プラグイン専用ページです。</p>
      <p>サイドバーの「ハロー」リンクから何度でも開けます。</p>
      <button id="hello-greet-btn" style="
        padding: 8px 16px; border-radius: 6px;
        background: var(--theme-accent); color: var(--theme-accent-fg);
        border: none; cursor: pointer; font-size: 14px;
      ">挨拶トーストを出す</button>
    `;
    el.appendChild(root);
    const btn = root.querySelector('#hello-greet-btn');
    const onClick = () => ctx.ui.toast('Hello, world from page!', 'ok');
    btn.addEventListener('click', onClick);
    return () => {
      btn.removeEventListener('click', onClick);
    };
  });
  ctx.nav.addPage({ href: '/plugin/com.example.hello-world/main', label: 'ハロー' });

  ctx.events.on('player:play', (ev) => {
    ctx.log.info('played', ev.videoId, 'at', ev.currentTime);
  });
}

export function deactivate() {}
