import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { alertDialog, confirmDialog } from './dialogs';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('confirmDialog', () => {
  test('uses the synchronous answer of a plain browser', async () => {
    vi.stubGlobal('confirm', () => true);
    await expect(confirmDialog('x')).resolves.toBe(true);
    vi.stubGlobal('confirm', () => false);
    await expect(confirmDialog('x')).resolves.toBe(false);
  });

  test('waits for the answer of the Tauri dialog plugin, which returns a Promise', async () => {
    vi.stubGlobal('confirm', async () => false);
    await expect(confirmDialog('x')).resolves.toBe(false);
    vi.stubGlobal('confirm', async () => true);
    await expect(confirmDialog('x')).resolves.toBe(true);
  });

  test('treats a dialog that could not be shown as not confirmed', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    vi.stubGlobal('confirm', () => Promise.reject(new Error('dialog.message not allowed')));
    await expect(confirmDialog('x')).resolves.toBe(false);
    vi.stubGlobal('confirm', () => {
      throw new Error('boom');
    });
    await expect(confirmDialog('x')).resolves.toBe(false);
  });
});

describe('alertDialog', () => {
  test('shows the message', async () => {
    const alert = vi.fn();
    vi.stubGlobal('alert', alert);
    await alertDialog('hello');
    expect(alert).toHaveBeenCalledWith('hello');
  });

  test('does not throw when the dialog fails', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    vi.stubGlobal('alert', () => Promise.reject(new Error('nope')));
    await expect(alertDialog('x')).resolves.toBeUndefined();
  });
});

describe('Tauri capability', () => {
  test('allows the message dialog that window.confirm and window.alert are routed to', () => {
    const cap = JSON.parse(readFileSync('src-tauri/capabilities/default.json', 'utf8')) as {
      permissions: string[];
    };
    expect(cap.permissions).toContain('dialog:allow-message');
  });
});
