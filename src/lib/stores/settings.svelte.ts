import { SvelteSet } from 'svelte/reactivity';
import { deleteSettingRaw, getSettings, setSettingRaw } from '$lib/api';

export type SettingDef<T> = {
  key: string;
  label: string;
  description?: string;
  section: 'playback' | 'comment' | 'niconico' | 'download' | 'library' | 'appearance' | 'advanced';
  default: T;
  kind: 'bool' | 'number' | 'select' | 'text';
  options?: { value: string; label: string }[];
  min?: number;
  max?: number;
  step?: number;
  order: number;
};

export const SETTING_DEFS = [
  {
    key: 'playback.resume_enabled',
    label: '続きから再生',
    description: '前回の再生位置から自動的に再生を再開する',
    section: 'playback',
    default: true,
    kind: 'bool',
    order: 10,
  },
  {
    key: 'playback.always_loop',
    label: '常にリピート再生',
    description: '動画を最後まで見たら自動的に最初から再生する',
    section: 'playback',
    default: false,
    kind: 'bool',
    order: 20,
  },
  {
    key: 'playback.autoplay',
    label: '自動再生',
    description: '動画を開いたら即座に再生を開始する',
    section: 'playback',
    default: true,
    kind: 'bool',
    order: 30,
  },
  {
    key: 'pip.auto_navigate',
    label: 'ページ移動時に自動的に PiP にする',
    description: '再生ページから別のページに移動する時に自動でミニプレイヤーを開始する',
    section: 'playback',
    default: false,
    kind: 'bool',
    order: 35,
  },
  {
    key: 'playback.autoplay_queue',
    label: 'プレイリスト/シリーズの連続再生',
    description: '連続再生キューが入っている時、現在の動画が終わると次の動画へ自動で遷移する',
    section: 'playback',
    default: true,
    kind: 'bool',
    order: 36,
  },
  {
    key: 'playback.record_niconico_view',
    label: 'ニコニコに視聴を記録する',
    description:
      'オンライン再生を始めた時、ニコニコの視聴履歴 (ログイン中) と再生数に記録する。niconico 側の仕様変更で、記録は明示的に送らないと残らなくなった',
    section: 'playback',
    default: true,
    kind: 'bool',
    order: 38,
  },
  {
    key: 'player.storyboard_preview',
    label: 'シークバーのシーンサムネイル',
    description:
      'シークバーにマウスを乗せた位置の場面を小さく表示する (ニコニコのストーリーボードを使う。ログイン中のオンライン再生のみ)',
    section: 'playback',
    default: true,
    kind: 'bool',
    order: 39,
  },
  {
    key: 'playback.default_rate',
    label: 'デフォルト再生速度',
    description: '動画を開いた直後の再生倍率',
    section: 'playback',
    default: 1.0,
    kind: 'select',
    options: [
      { value: '0.5', label: '0.5x' },
      { value: '0.75', label: '0.75x' },
      { value: '1.0', label: '1.0x' },
      { value: '1.25', label: '1.25x' },
      { value: '1.5', label: '1.5x' },
      { value: '2.0', label: '2.0x' },
    ],
    order: 40,
  },
  {
    key: 'playback.default_volume',
    label: 'デフォルト音量',
    description: '0〜1 の範囲',
    section: 'playback',
    default: 1.0,
    kind: 'number',
    min: 0,
    max: 1,
    step: 0.05,
    order: 50,
  },

  {
    key: 'comment.default_enabled',
    label: 'コメ初期表示',
    description: '動画を開いた時にコメントを表示するか',
    section: 'comment',
    default: true,
    kind: 'bool',
    order: 10,
  },
  {
    key: 'comment.default_opacity',
    label: 'コメ透明度',
    description: '0 (透明) 〜 1 (不透明)',
    section: 'comment',
    default: 1.0,
    kind: 'number',
    min: 0.1,
    max: 1.0,
    step: 0.05,
    order: 20,
  },
  {
    key: 'comment.mode',
    label: 'コメントの描画モード',
    description:
      'HTML5 互換は現行のニコニコ公式プレイヤーと同じ描き方。自動は投稿日時から Flash 時代のコメントを Flash 風に描き分ける (昔のコメントアートの再現向け)',
    section: 'comment',
    default: 'html5',
    kind: 'select',
    options: [
      { value: 'html5', label: 'HTML5 互換 (現行プレイヤー)' },
      { value: 'default', label: '自動 (投稿日時で Flash / HTML5 を切り替え)' },
      { value: 'flash', label: 'Flash 風' },
    ],
    order: 30,
  },
  {
    key: 'comment.keep_ca',
    label: 'コメントアートの崩れを抑える',
    description:
      'コメントアート (CA) を投稿したと推定されるユーザーのコメントを別の層で配置して、ほかのコメントに押されて CA が崩れるのを抑える',
    section: 'comment',
    default: false,
    kind: 'bool',
    order: 40,
  },
  {
    key: 'comment.scale',
    label: 'コメントの大きさ',
    description:
      '1.0 で公式と同じ大きさ。変えるとコメントアートが崩れやすいので「コメントアートの崩れを抑える」との併用がおすすめ',
    section: 'comment',
    default: 1.0,
    kind: 'number',
    min: 0.5,
    max: 2.0,
    step: 0.05,
    order: 50,
  },
  {
    key: 'comment.renderer',
    label: 'コメントの描画方式',
    description:
      '自動は Windows (WebView2) では WebGL2 で描き (使えなければ Canvas 2D)、macOS / Linux では Canvas 2D にする。表示が乱れる時は Canvas 2D を選ぶ',
    section: 'comment',
    default: 'auto',
    kind: 'select',
    options: [
      { value: 'auto', label: '自動' },
      { value: 'webgl2', label: 'WebGL2' },
      { value: 'canvas2d', label: 'Canvas 2D' },
    ],
    order: 60,
  },

  {
    key: 'ng.niconico_import_enabled',
    label: 'ニコニコの NG 設定を取り込む',
    description:
      'NG ルール画面に「ニコニコの NG 設定を取り込む」ボタンを出す。ニコニコ側の NG (コメント・ユーザー ID) をローカルの NG ルールへ追加するだけで、ニコニコ側は変更しない',
    section: 'niconico',
    default: false,
    kind: 'bool',
    order: 10,
  },
  {
    key: 'playback.sync_niconico_position',
    label: 'ニコニコに再生位置を保存する',
    description:
      'オンライン再生の一時停止・終了・ページ移動の時に、再生位置をニコニコの視聴履歴へ送る (「ニコニコに視聴を記録する」が ON の時だけ)。プレミアム会員はニコニコ側に保存された続きの位置からも再生できる',
    section: 'niconico',
    default: false,
    kind: 'bool',
    order: 20,
  },
  {
    key: 'search.suggest_enabled',
    label: '検索キーワードのサジェスト',
    description:
      'オンライン検索の入力中にニコニコの検索候補を出す (入力中の文字がニコニコへ送られる)',
    section: 'niconico',
    default: false,
    kind: 'bool',
    order: 30,
  },
  {
    key: 'video.contents_tree_enabled',
    label: 'コンテンツツリーを表示する',
    description: '動画ページに親作品・子作品 (コンテンツツリー) を表示する',
    section: 'niconico',
    default: false,
    kind: 'bool',
    order: 40,
  },

  {
    key: 'download.parallelism',
    label: '並列ダウンロード数',
    description: '同時に DL する動画の最大本数',
    section: 'download',
    default: 2,
    kind: 'number',
    min: 1,
    max: 10,
    step: 1,
    order: 10,
  },
  {
    key: 'download.default_quality',
    label: 'デフォルト画質',
    description: 'auto は yt-dlp 任せ (最高画質)',
    section: 'download',
    default: 'auto',
    kind: 'select',
    options: [
      { value: 'auto', label: '自動 (最高)' },
      { value: '1080p', label: '1080p' },
      { value: '720p', label: '720p' },
      { value: '480p', label: '480p' },
      { value: '360p', label: '360p' },
    ],
    order: 20,
  },
  {
    key: 'ytdlp.update_channel',
    label: 'yt-dlp の追従チャンネル',
    description: 'nightly は niconico の仕様変更への追従が早いが、不安定なこともある',
    section: 'download',
    default: 'stable',
    kind: 'select',
    options: [
      { value: 'stable', label: '安定版 (stable)' },
      { value: 'nightly', label: '毎日ビルド (nightly)' },
    ],
    order: 30,
  },
  {
    key: 'ytdlp.auto_check',
    label: 'yt-dlp の更新を自動で確認',
    description: '起動時に 1 日 1 回まで確認する (インストールはしない)',
    section: 'download',
    default: true,
    kind: 'bool',
    order: 40,
  },
  {
    key: 'ytdlp.auto_install',
    label: 'yt-dlp を自動で更新',
    description: '新しい版が見つかったら確認なしでインストールする',
    section: 'download',
    default: false,
    kind: 'bool',
    order: 50,
  },

  {
    key: 'library.default_view',
    label: '表示モード',
    section: 'library',
    default: 'grid',
    kind: 'select',
    options: [
      { value: 'grid', label: 'グリッド' },
      { value: 'list', label: 'リスト' },
    ],
    order: 10,
  },
  {
    key: 'library.default_sort',
    label: 'デフォルトソート',
    section: 'library',
    default: 'downloaded_at_desc',
    kind: 'select',
    options: [
      { value: 'downloaded_at_desc', label: 'DL 新しい順' },
      { value: 'posted_at_desc', label: '投稿日 新しい順' },
      { value: 'title_asc', label: 'タイトル昇順' },
      { value: 'play_count_desc', label: '再生回数順' },
    ],
    order: 20,
  },

  {
    key: 'appearance.theme',
    label: 'テーマ',
    description: 'アプリ全体の配色と質感',
    section: 'appearance',
    default: 'dark',
    kind: 'select',
    options: [
      { value: 'dark', label: 'ダーク' },
      { value: 'niconico-classic', label: 'ニコニコクラシック' },
    ],
    order: 10,
  },
  {
    key: 'appearance.expand_description',
    label: '説明文を常に展開',
    description: '動画ページの説明文を最初から開いた状態で表示する',
    section: 'appearance',
    default: false,
    kind: 'bool',
    order: 20,
  },

  {
    key: 'advanced.log_level',
    label: 'ログレベル',
    description: 'NNDD_LOG 環境変数より優先度低 (再起動で反映)',
    section: 'advanced',
    default: 'info',
    kind: 'select',
    options: [
      { value: 'error', label: 'error' },
      { value: 'warn', label: 'warn' },
      { value: 'info', label: 'info' },
      { value: 'debug', label: 'debug' },
      { value: 'trace', label: 'trace' },
    ],
    order: 10,
  },
  {
    key: 'plugins.enabled',
    label: 'プラグイン機構を有効にする',
    description: 'OFF にするとインストール済みプラグインも一切ロードされない (再起動で反映)',
    section: 'advanced',
    default: true,
    kind: 'bool',
    order: 90,
  },
] as const satisfies readonly SettingDef<unknown>[];

export type SettingKey = (typeof SETTING_DEFS)[number]['key'];

const cache = $state<Record<string, string>>({});
let loaded = $state(false);
let loadPromise: Promise<void> | null = null;

const LS_THEME_KEY = 'appearance.theme';

function syncThemeToLocalStorage(value: string | null): void {
  if (typeof globalThis === 'undefined') return;
  const ls = (globalThis as unknown as { localStorage?: Storage }).localStorage;
  if (!ls) return;
  try {
    if (value == null) ls.removeItem(LS_THEME_KEY);
    else ls.setItem(LS_THEME_KEY, value);
  } catch {
    /* localStorage 不可環境 (シークレットモード等) は無視 */
  }
}

const seededKeys = new SvelteSet<string>();
if (typeof globalThis !== 'undefined') {
  const ls = (globalThis as unknown as { localStorage?: Storage }).localStorage;
  if (ls) {
    try {
      const t = ls.getItem(LS_THEME_KEY);
      if (t != null) {
        cache[LS_THEME_KEY] = t;
        seededKeys.add(LS_THEME_KEY);
      }
    } catch {
      /* localStorage 不可環境は無視 */
    }
  }
}

export function loadSettings(): Promise<void> {
  if (loadPromise) return loadPromise;
  const attempt = (async () => {
    try {
      const all = await getSettings();
      for (const k of Object.keys(all)) {
        cache[k] = all[k];
        seededKeys.delete(k);
      }
      for (const k of seededKeys) {
        delete cache[k];
      }
      seededKeys.clear();
      syncThemeToLocalStorage(all[LS_THEME_KEY] ?? null);
    } finally {
      loaded = true;
    }
  })();
  loadPromise = attempt;
  attempt.catch(() => {
    if (loadPromise === attempt) loadPromise = null;
  });
  return attempt;
}

export function isLoaded(): boolean {
  return loaded;
}

function defOf(key: string): SettingDef<unknown> | undefined {
  return SETTING_DEFS.find((d) => d.key === key);
}

function parseValue(def: SettingDef<unknown>, raw: string | undefined): unknown {
  if (raw == null) return def.default;
  switch (def.kind) {
    case 'bool':
      return raw === 'true';
    case 'number': {
      const n = Number(raw);
      return Number.isFinite(n) ? n : def.default;
    }
    case 'select': {
      if (typeof def.default !== 'number') return raw;
      const n = raw.trim() === '' ? NaN : Number(raw);
      return Number.isFinite(n) ? n : def.default;
    }
    default:
      return raw;
  }
}

export function getSetting<T = unknown>(key: SettingKey): T {
  const def = defOf(key);
  if (!def) {
    throw new Error(`unknown setting key: ${key}`);
  }
  return parseValue(def, cache[key]) as T;
}

export const getBool = (key: SettingKey) => getSetting<boolean>(key);
export const getNum = (key: SettingKey) => getSetting<number>(key);
export const getStr = (key: SettingKey) => getSetting<string>(key);

export async function setSetting(key: SettingKey, value: unknown): Promise<void> {
  const raw = String(value);
  cache[key] = raw;
  await setSettingRaw(key, raw);
  if (key === LS_THEME_KEY) syncThemeToLocalStorage(raw);
}

export async function resetSetting(key: SettingKey): Promise<void> {
  await resetRawSetting(key);
}

export function get(key: SettingKey): unknown {
  return parseValue(defOf(key)!, cache[key]);
}

export function getRawSetting(key: string): string | undefined {
  return cache[key];
}

export async function setRawSetting(key: string, value: string): Promise<void> {
  cache[key] = value;
  await setSettingRaw(key, value);
  if (key === LS_THEME_KEY) syncThemeToLocalStorage(value);
}

export async function resetRawSetting(key: string): Promise<void> {
  delete cache[key];
  await deleteSettingRaw(key);
  if (key === LS_THEME_KEY) syncThemeToLocalStorage(null);
}
