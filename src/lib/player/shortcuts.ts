export type PlayerActions = {
  togglePlay: () => void;
  seekDelta: (deltaSec: number) => void;
  jumpToFraction: (frac: number) => void;
  toggleComments: () => void;
  toggleFullscreen: () => void;
  toggleMute: () => void;
  setAbIn: () => void;
  setAbOut: () => void;
  toggleAbLoop: () => void;
  volumeDelta: (delta: number) => void;
  frameStep: (forward: boolean) => void;
  togglePip?: () => void;
  pluginKeys?: Record<string, () => void>;
};

export function bindShortcuts(target: HTMLElement | Window, a: PlayerActions): () => void {
  // プレイヤーのシークバー・音量スライダーにフォーカスが残っていてもショートカットを
  // 効かせる (触った後に Space / F が効かなくならないように)。ほかの入力欄
  // (チェックボックスや焼き込みパネルのスライダーなど) は自分のキー操作を優先する。
  function isTextField(el: EventTarget | null): boolean {
    if (!(el instanceof HTMLElement)) return false;
    const tag = el.tagName;
    if (tag === 'INPUT') {
      const isPlayerSlider =
        (el as HTMLInputElement).type === 'range' && el.closest('[data-player-controls]') != null;
      return !isPlayerSlider;
    }
    return tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
  }

  function onKey(event: KeyboardEvent) {
    if (isTextField(event.target)) return;
    if (event.altKey || event.metaKey) return;

    const big = event.shiftKey ? 1 : event.ctrlKey ? 30 : 5;
    switch (event.key) {
      case ' ':
        event.preventDefault();
        a.togglePlay();
        return;
      case 'ArrowLeft':
        event.preventDefault();
        a.seekDelta(-big);
        return;
      case 'ArrowRight':
        event.preventDefault();
        a.seekDelta(big);
        return;
      case 'ArrowUp':
        event.preventDefault();
        a.volumeDelta(0.05);
        return;
      case 'ArrowDown':
        event.preventDefault();
        a.volumeDelta(-0.05);
        return;
      case ',':
        event.preventDefault();
        a.frameStep(false);
        return;
      case '.':
        event.preventDefault();
        a.frameStep(true);
        return;
      case 'c':
      case 'C':
        a.toggleComments();
        return;
      case 'f':
      case 'F':
        a.toggleFullscreen();
        return;
      case 'm':
      case 'M':
        a.toggleMute();
        return;
      case 'i':
      case 'I':
        a.setAbIn();
        return;
      case 'o':
      case 'O':
        a.setAbOut();
        return;
      case 'l':
      case 'L':
        a.toggleAbLoop();
        return;
      case 'p':
      case 'P':
        if (a.togglePip) {
          event.preventDefault();
          a.togglePip();
        }
        return;
      case 'Escape': {
        const d = document as Document & {
          fullscreenElement?: Element | null;
          webkitFullscreenElement?: Element | null;
        };
        const inFs = d.fullscreenElement ?? d.webkitFullscreenElement;
        if (inFs) a.toggleFullscreen();
        return;
      }
      default:
        if (/^[0-9]$/.test(event.key)) {
          a.jumpToFraction(Number(event.key) / 10);
          return;
        }
        if (a.pluginKeys) {
          const handler = a.pluginKeys[event.key];
          if (handler) {
            try {
              handler();
            } catch (err) {
              console.error('[plugin shortcut] threw:', err);
            }
          }
        }
    }
  }

  target.addEventListener('keydown', onKey as EventListener);
  return () => target.removeEventListener('keydown', onKey as EventListener);
}
