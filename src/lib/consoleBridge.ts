import { invoke } from '@tauri-apps/api/core';
import { disableSubtleCryptoOnce } from './player/disableSubtleCrypto';

type Level = 'log' | 'debug' | 'info' | 'warn' | 'error';

function format(args: unknown[]): string {
  return args
    .map((value) => {
      if (typeof value === 'string') return value;
      if (value instanceof Error) return `${value.name}: ${value.message}`;
      try {
        return JSON.stringify(value);
      } catch {
        return String(value);
      }
    })
    .join(' ');
}

let installed = false;

export function installConsoleBridge() {
  if (installed) return;
  installed = true;

  disableSubtleCryptoOnce();

  const levels: Level[] = ['log', 'debug', 'info', 'warn', 'error'];
  for (const level of levels) {
    const original = console[level].bind(console);
    console[level] = (...args: unknown[]) => {
      original(...args);
      void invoke('web_log', { level, message: format(args) }).catch(() => undefined);
    };
  }

  window.addEventListener('error', (event) => {
    void invoke('web_log', {
      level: 'error',
      message: `[uncaught] ${event.message} @ ${event.filename}:${event.lineno}:${event.colno}`,
    }).catch(() => undefined);
  });
  window.addEventListener('unhandledrejection', (event) => {
    const reason =
      event.reason instanceof Error
        ? (event.reason.stack ?? event.reason.message)
        : String(event.reason);
    void invoke('web_log', {
      level: 'error',
      message: `[unhandledrejection] ${reason}`,
    }).catch(() => undefined);
  });
}
