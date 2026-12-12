function htmlEscape(input: string): string {
  return input
    .replace(/&/g, '&amp;')
    .replace(/"/g, '&quot;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/'/g, '&#39;');
}

export type FixtureBuildOptions = {
  featuredKey: string;
  label: string;
  term: 'hour' | '24h' | 'week' | 'month' | 'total';
  itemCount: number;
  tag?: string | null;
  hasNext?: boolean;
  maxItemCount?: number;
};

export type FixtureItem = {
  type: string;
  id: string;
  contentType: string;
  title: string;
  registeredAt: string;
  count: { view: number; comment: number; mylist: number; like: number };
  thumbnail: { url: string; middleUrl: string; largeUrl: string };
  duration: number;
  shortDescription: string;
  latestCommentSummary: string;
  isChannelVideo: boolean;
  isPaymentRequired: boolean;
  playbackPosition: null;
  owner: {
    ownerType: string;
    type: string;
    visibility: string;
    id: string;
    name: string;
    iconUrl: string;
  };
  requireSensitiveMasking: boolean;
  videoLive: null;
  isMuted: boolean;
};

export function buildFixtureItems(count: number, base = 0): FixtureItem[] {
  const items: FixtureItem[] = [];
  for (let i = 0; i < count; i += 1) {
    const idx = base + i;
    items.push({
      type: 'essential',
      id: `sm${(46300000 + idx).toString()}`,
      contentType: 'long',
      title: `テスト動画 ${idx + 1} 「特殊文字 <strong>太字</strong> & 「クォート」 'シングル' \\バックスラッシュ\\」`,
      registeredAt: `2026-05-${(1 + (idx % 17)).toString().padStart(2, '0')}T12:00:00+09:00`,
      count: { view: 1000 + idx * 10, comment: 100 + idx, mylist: 10 + (idx % 9), like: 50 + idx },
      thumbnail: {
        url: `https://nicovideo.cdn.nimg.jp/thumbnails/${idx}/${idx}.thumb`,
        middleUrl: `https://nicovideo.cdn.nimg.jp/thumbnails/${idx}/${idx}.M`,
        largeUrl: `https://nicovideo.cdn.nimg.jp/thumbnails/${idx}/${idx}.L`,
      },
      duration: 60 + idx,
      shortDescription: `テスト動画 ${idx + 1} の説明 — 含む 改行\nと タブ\t と Unicode 💯🎉`,
      latestCommentSummary: 'コメント1 コメント2 「特殊」',
      isChannelVideo: false,
      isPaymentRequired: false,
      playbackPosition: null,
      owner: {
        ownerType: 'user',
        type: 'user',
        visibility: 'visible',
        id: `${1000 + idx}`,
        name: `ユーザー${idx}`,
        iconUrl: `https://example.invalid/user/${idx}.jpg`,
      },
      requireSensitiveMasking: false,
      videoLive: null,
      isMuted: false,
    });
  }
  return items;
}

export function buildServerResponseJson(opts: FixtureBuildOptions): string {
  const items = buildFixtureItems(opts.itemCount);
  const body = {
    meta: { status: 200, code: 'HTTP_200' },
    data: {
      metadata: { title: `動画ランキング「${opts.label}」 - ニコニコ動画` },
      response: {
        $getTeibanRanking: {
          data: {
            featuredKey: opts.featuredKey,
            label: opts.label,
            tag: opts.tag ?? null,
            maxItemCount: opts.maxItemCount ?? 1000,
            items,
            hasNext: opts.hasNext ?? true,
          },
        },
        page: {
          pagination: { page: 1, pageSize: 100, totalCount: 1000, maxPage: null },
          currentTag: opts.tag ?? null,
          currentTerm: opts.term,
          availableTerms: [
            { label: '毎時', value: 'hour' },
            { label: '24時間', value: '24h' },
            { label: '週間', value: 'week' },
            { label: '月間', value: 'month' },
            { label: '全期間', value: 'total' },
          ],
        },
      },
    },
  };
  return JSON.stringify(body);
}

function wrapServerResponseHtml(
  json: string,
  title: string,
  attributeOrder: 'name-first' | 'content-first',
): string {
  const escaped = htmlEscape(json);
  const meta =
    attributeOrder === 'name-first'
      ? `<meta name="server-response" content="${escaped}">`
      : `<meta content="${escaped}" name="server-response">`;
  return `<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8">
<title>${title}</title>
${meta}
</head>
<body>
<div id="app">noop</div>
</body>
</html>`;
}

export function buildFixtureHtml(
  opts: FixtureBuildOptions,
  attributeOrder: 'name-first' | 'content-first' = 'name-first',
): string {
  return wrapServerResponseHtml(
    buildServerResponseJson(opts),
    `ranking fixture: ${opts.label} ${opts.term}`,
    attributeOrder,
  );
}

export type WatchFixtureTag = { name: string; isLocked: boolean };

export type WatchFixtureGenre = { key?: string; label?: string; isNotSet?: boolean } | null;

export function buildWatchServerResponseJson(
  tags: ReadonlyArray<WatchFixtureTag>,
  genre: WatchFixtureGenre = { key: 'game', label: 'ゲーム', isNotSet: false },
): string {
  return JSON.stringify({
    meta: { status: 200, code: 'HTTP_200' },
    data: {
      metadata: { title: 'テスト動画 - ニコニコ動画' },
      response: {
        $watchV4: {
          data: {
            responseType: 'normal',
            video: { id: 'sm9', title: 'テスト動画' },
            tags: { items: tags, hasR18Tag: false, isPublishedNicoscript: false },
            genre,
          },
        },
        pcweb: {},
      },
    },
  });
}

export function buildWatchHtml(
  tags: ReadonlyArray<WatchFixtureTag>,
  attributeOrder: 'name-first' | 'content-first' = 'name-first',
  genre?: WatchFixtureGenre,
): string {
  return wrapServerResponseHtml(
    buildWatchServerResponseJson(tags, genre),
    'watch fixture',
    attributeOrder,
  );
}
