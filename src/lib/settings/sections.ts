import { SETTING_DEFS } from '$lib/stores/settings.svelte';

export const SETTINGS_SECTIONS: { id: string; label: string; description?: string }[] = [
  { id: 'playback', label: '再生', description: '動画プレイヤーの動作' },
  { id: 'comment', label: 'コメント', description: 'コメ表示の初期値' },
  {
    id: 'niconico',
    label: 'ニコニコ連携 (オプション)',
    description: 'ニコニコの API を使う追加機能。どれも既定は OFF',
  },
  { id: 'download', label: 'ダウンロード', description: 'yt-dlp 経由 DL の挙動' },
  { id: 'library', label: 'ライブラリ', description: 'DL 済み一覧の表示' },
  { id: 'appearance', label: '外観' },
  { id: 'advanced', label: '高度な設定' },
  { id: 'plugins', label: 'プラグイン', description: 'インストール済みプラグインの管理' },
];

/** セクションに属する設定定義を表示順に返す */
export function defsForSection(id: string) {
  return [...SETTING_DEFS].filter((d) => d.section === id).sort((a, b) => a.order - b.order);
}
