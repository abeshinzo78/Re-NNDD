import { invoke } from '@tauri-apps/api/core';

export type ThumbFallbackParams = {
  videoId?: string | null;
};

const TRANSPARENT_PX =
  'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';

const resolveCache = new Map<string, Promise<string | null>>();

function resolveAuthoritative(videoId: string): Promise<string | null> {
  const cached = resolveCache.get(videoId);
  if (cached) return cached;
  const pending = invoke<string | null>('resolve_thumbnail_url', { videoId })
    .then((url) => {
      if (!url) resolveCache.delete(videoId);
      return url ?? null;
    })
    .catch(() => {
      resolveCache.delete(videoId);
      return null;
    });
  resolveCache.set(videoId, pending);
  return pending;
}

function sameUrl(a: string, b: string): boolean {
  const norm = (s: string) => s.split('#')[0].trim();
  return norm(a) === norm(b);
}

export function thumbFallback(img: HTMLImageElement, params: ThumbFallbackParams = {}) {
  let videoId = params.videoId ?? null;
  let destroyed = false;
  let episodeSrc: string | null = null;
  let triedResolve = false;
  let triedRetry = false;
  let token = 0;

  function showPlaceholder() {
    img.dataset.thumbBroken = 'true';
    if (!img.style.background) {
      img.style.background = 'var(--theme-bg, #1b1b1b)';
    }
    episodeSrc = TRANSPARENT_PX;
    img.src = TRANSPARENT_PX;
  }

  async function onError() {
    if (destroyed) return;
    const current = img.src;
    if (!current || current === TRANSPARENT_PX) return;

    if (current !== episodeSrc) {
      episodeSrc = current;
      triedResolve = false;
      triedRetry = false;
      token += 1;
      delete img.dataset.thumbBroken;
    }
    if (img.dataset.thumbBroken === 'true') return;

    const myToken = token;
    const broken = current;
    const superseded = () => destroyed || myToken !== token || img.src !== broken;

    if (!triedResolve) {
      triedResolve = true;
      if (videoId) {
        const fresh = await resolveAuthoritative(videoId);
        if (superseded()) return;
        if (fresh && !sameUrl(fresh, broken)) {
          episodeSrc = fresh;
          img.src = fresh;
          return;
        }
      }
    }

    if (!triedRetry) {
      triedRetry = true;
      window.setTimeout(() => {
        if (superseded()) return;
        img.removeAttribute('src');
        window.setTimeout(() => {
          if (destroyed || myToken !== token || img.getAttribute('src')) return;
          img.src = broken;
        }, 30);
      }, 300);
      return;
    }

    showPlaceholder();
  }

  img.addEventListener('error', onError);

  return {
    update(next: ThumbFallbackParams) {
      const nextId = next?.videoId ?? null;
      if (nextId !== videoId) {
        videoId = nextId;
        token += 1;
      }
    },
    destroy() {
      destroyed = true;
      img.removeEventListener('error', onError);
    },
  };
}
