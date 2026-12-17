import { getBool } from '$lib/stores/settings.svelte';
import type { PluginNavEntry } from '$lib/plugins/types';
import {
  advanceQueue,
  getQueue,
  hasNextInQueue,
  itemHref,
  queueIndexOf,
  type PlaybackQueue,
} from '$lib/stores/playbackQueue';
import { loadSearchState } from '$lib/stores/searchState';
import type { WatchOwner } from './types';

export type BackLink = PluginNavEntry;

export function tagSearchHref(tag: string): string {
  return `/search?q=${encodeURIComponent(tag)}&targets=tagsExact`;
}

function openedFromQueue(url: URL): boolean {
  return url.searchParams.get('from') === 'queue';
}

export function computeDefaultLoop(url: URL, videoId: string): boolean {
  if (!getBool('playback.always_loop')) return false;
  return !(openedFromQueue(url) && hasNextInQueue(videoId));
}

export function shouldForceAutoplay(url: URL, videoId: string): boolean {
  if (!openedFromQueue(url)) return false;
  const q = getQueue();
  if (!q) return false;
  return q.items[q.index]?.videoId === videoId;
}

export function advanceQueueAfter(currentVideoId: string): string | null {
  if (!getBool('playback.autoplay_queue')) return null;
  const q = getQueue();
  const idx = q ? queueIndexOf(q, currentVideoId) : -1;
  const nxt = idx < 0 ? undefined : q!.items[idx + 1];
  if (!nxt) return null;
  advanceQueue();
  return itemHref(nxt);
}

export function queueBackLink(q: PlaybackQueue): BackLink | null {
  switch (q.context) {
    case 'series':
      return { href: `/series/${q.contextId}`, label: `← シリーズ「${q.label}」に戻る` };
    case 'mylist':
      return {
        href: `/playlists?mylistId=${encodeURIComponent(q.contextId)}`,
        label: `← マイリスト「${q.label}」に戻る`,
      };
    case 'smart':
      return {
        href: `/playlists/smart/${q.contextId}`,
        label: `← スマートプレイリスト「${q.label}」に戻る`,
      };
    case 'library':
      return LIBRARY_BACK;
    default:
      return null;
  }
}

const SEARCH_BACK: BackLink = { href: '/search', label: '← 検索に戻る' };
const LIBRARY_BACK: BackLink = { href: '/library', label: '← ライブラリに戻る' };
const HISTORY_BACK: BackLink = { href: '/history', label: '← 履歴に戻る' };

function userPageQuery(kind: string, name: string, icon: string): string {
  let qs = `kind=${encodeURIComponent(kind)}`;
  if (name) qs += `&name=${encodeURIComponent(name)}`;
  if (icon) qs += `&icon=${encodeURIComponent(icon)}`;
  return qs;
}

/** オンライン再生ページ (/video/[id]) の「戻る」リンク。遷移元を表す `from` パラメータから決める。 */
export function onlineBackLink(url: URL): BackLink {
  const params = url.searchParams;
  switch (params.get('from')) {
    case 'history':
      return HISTORY_BACK;
    case 'user': {
      const uid = params.get('uid');
      if (!uid) return SEARCH_BACK;
      const name = params.get('name') ?? '';
      const qs = userPageQuery(params.get('kind') ?? 'user', name, params.get('icon') ?? '');
      return { href: `/user/${uid}?${qs}`, label: `← ${name || uid} の投稿動画に戻る` };
    }
    case 'series': {
      const sid = params.get('seriesId') ?? '';
      if (!sid) return SEARCH_BACK;
      const stitle = params.get('seriesTitle') ?? '';
      return { href: `/series/${sid}`, label: `← シリーズ「${stitle || sid}」に戻る` };
    }
    case 'ranking':
      return { href: '/ranking', label: '← ランキングに戻る' };
    case 'queue': {
      const q = getQueue();
      if (!q) return SEARCH_BACK;
      const link = queueBackLink(q);
      if (link) return link;
      if (q.context === 'user') {
        return { href: `/user/${q.contextId}`, label: `← 「${q.label}」の投稿動画に戻る` };
      }
      return { href: '/playlists', label: '← プレイリストに戻る' };
    }
    default: {
      const prev = loadSearchState();
      return prev?.lastQuery
        ? { href: '/search', label: `← 「${prev.lastQuery}」の検索結果に戻る` }
        : SEARCH_BACK;
    }
  }
}

/** ローカル再生ページ (/library/[id]) の「戻る」リンク。 */
export function localBackLink(url: URL): BackLink {
  const from = url.searchParams.get('from');
  if (from === 'history') return HISTORY_BACK;
  if (from === 'queue') {
    const q = getQueue();
    return (q && queueBackLink(q)) ?? LIBRARY_BACK;
  }
  return LIBRARY_BACK;
}

/** 投稿者 (ユーザー / チャンネル) ページへのリンク。 */
export function ownerPageHref(owner: WatchOwner): string {
  let href = `/user/${owner.id}?kind=${owner.kind}`;
  if (owner.nickname) href += `&name=${encodeURIComponent(owner.nickname)}`;
  if (owner.iconUrl) href += `&icon=${encodeURIComponent(owner.iconUrl)}`;
  return href;
}

/** シリーズ内の動画へのリンク。再生ページの「戻る」でシリーズへ戻れるよう遷移元を付ける。 */
export function seriesVideoHref(id: string, seriesId: number, seriesTitle: string): string {
  return `/video/${encodeURIComponent(id)}?from=series&seriesId=${seriesId}&seriesTitle=${encodeURIComponent(seriesTitle)}`;
}
