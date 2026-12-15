// @vitest-environment jsdom
import { afterEach, describe, expect, test } from 'vitest';

import { bindShortcuts, type PlayerActions } from './shortcuts';

function actions(): PlayerActions & { calls: string[] } {
  const calls: string[] = [];
  const rec = (name: string) => () => {
    calls.push(name);
  };
  return {
    calls,
    togglePlay: rec('togglePlay'),
    seekDelta: (d) => calls.push(`seek:${d}`),
    jumpToFraction: (f) => calls.push(`jump:${f}`),
    toggleComments: rec('toggleComments'),
    toggleFullscreen: rec('toggleFullscreen'),
    toggleMute: rec('toggleMute'),
    setAbIn: rec('setAbIn'),
    setAbOut: rec('setAbOut'),
    toggleAbLoop: rec('toggleAbLoop'),
    volumeDelta: (d) => calls.push(`volume:${d}`),
    frameStep: (f) => calls.push(`frame:${f}`),
  };
}

function press(target: HTMLElement, key: string) {
  const ev = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
  target.dispatchEvent(ev);
  return ev;
}

function input(type: string, parent: HTMLElement = document.body) {
  const el = document.createElement('input');
  el.type = type;
  parent.appendChild(el);
  return el;
}

describe('bindShortcuts', () => {
  let unbind: (() => void) | null = null;
  afterEach(() => {
    unbind?.();
    unbind = null;
    document.body.innerHTML = '';
  });

  test('プレイヤーのスライダーにフォーカスがあってもショートカットが効く', () => {
    const a = actions();
    unbind = bindShortcuts(window, a);
    const controls = document.createElement('div');
    controls.setAttribute('data-player-controls', '');
    document.body.appendChild(controls);
    const range = input('range', controls);
    const ev = press(range, ' ');
    press(range, 'f');
    press(range, 'ArrowRight');
    expect(a.calls).toEqual(['togglePlay', 'toggleFullscreen', 'seek:5']);
    expect(ev.defaultPrevented).toBe(true);
  });

  test('プレイヤー外のスライダーやチェックボックスは自分のキー操作を優先する', () => {
    const a = actions();
    unbind = bindShortcuts(window, a);
    const range = input('range');
    const checkbox = input('checkbox');
    const radio = input('radio');
    const spaceOnCheckbox = press(checkbox, ' ');
    press(range, 'ArrowRight');
    press(radio, ' ');
    expect(a.calls).toEqual([]);
    expect(spaceOnCheckbox.defaultPrevented).toBe(false);
  });

  test('文字入力欄・テキストエリア・セレクトでは効かない', () => {
    const a = actions();
    unbind = bindShortcuts(window, a);
    const text = input('text');
    const area = document.createElement('textarea');
    const select = document.createElement('select');
    document.body.append(area, select);
    press(text, ' ');
    press(area, 'f');
    press(select, 'ArrowDown');
    expect(a.calls).toEqual([]);
  });
});
