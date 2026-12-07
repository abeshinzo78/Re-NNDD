let applied = false;

export function disableSubtleCryptoOnce(): boolean {
  if (typeof globalThis === 'undefined') return false;
  const cryptoObj = (globalThis as { crypto?: Crypto }).crypto;
  if (!cryptoObj) return false;

  if (applied && cryptoObj.subtle == null) return true;

  let success = false;
  try {
    Object.defineProperty(cryptoObj, 'subtle', {
      configurable: true,
      get: () => undefined,
    });
    success = cryptoObj.subtle == null;
  } catch (e) {
    console.warn('[disableSubtleCrypto] defineProperty failed', e);
  }

  if (!success) {
    try {
      (cryptoObj as { subtle?: unknown }).subtle = undefined;
      success = cryptoObj.subtle == null;
    } catch (e) {
      console.warn('[disableSubtleCrypto] direct assignment failed', e);
    }
  }

  if (success) {
    applied = true;
    console.info('[disableSubtleCrypto] crypto.subtle hidden — hls.js will use JS AES');
  } else {
    console.error(
      '[disableSubtleCrypto] could not hide crypto.subtle — fragParsingError likely persists',
    );
  }
  return success;
}
