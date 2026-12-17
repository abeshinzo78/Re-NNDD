# Re:NNDD プラグイン開発ガイド

Re:NNDD は、JavaScript で書いたプラグインで画面や操作を足せます。動くサンプルが [`examples/plugins/`](../examples/plugins/) にあります。

- [`hello-world/`](../examples/plugins/hello-world/): トースト、コマンドパレットの項目、動画カードのメニュー、プレイヤーのボタン、専用ページをひとつずつ足す最小の例
- [`play-stats/`](../examples/plugins/play-stats/): 再生時間を動画ごとに数えてダッシュボードに出す例。設定項目の登録とイベントの購読を使う

> [!WARNING]
> プラグインはサンドボックスなしで、アプリ本体と同じ権限で動きます。信頼できる提供元のものだけを入れてください。
>
> 設定 → 高度な設定 →「プラグイン機構を有効にする」を OFF にして再起動すると、インストール済みのプラグインも一切読み込まれません。不具合の原因がプラグインかどうかを切り分けるときにも使えます。

## インストール

1. `manifest.json` がルート直下に来るように ZIP を作る（フォルダごとではなく、中身を圧縮する）。

   ```bash
   cd examples/plugins/hello-world
   zip -r ../hello-world.zip .
   ```

2. 設定 → プラグイン →「ZIP からインストール」で ZIP を選ぶ。
3. 一覧に出たら、トグルで有効にする（インストール直後は無効）。

ZIP の中身は `<データ保存場所>/plugins/<id>/` に展開されます。データ保存場所は設定の「アプリ情報」で確認できます。同じ ID のプラグインを入れ直すと、上書きするか聞かれます。ZIP 本体と展開後の合計はそれぞれ 200 MiB まで、中のファイルは 1 つ 50 MiB までです。

## manifest.json

```json
{
  "id": "com.example.my-plugin",
  "name": "My Plugin",
  "version": "0.1.0",
  "entry": "index.js",
  "description": "短い説明",
  "author": "Your Name",
  "homepage": "https://example.com",
  "minAppVersion": "0.4.0",
  "permissions": ["settings.read", "settings.write", "commands"]
}
```

| フィールド      | 必須 | 内容                                                            |
| --------------- | ---- | --------------------------------------------------------------- |
| `id`            | ○    | 3〜64 文字。英小文字・数字・`.` `_` `-`（先頭は英小文字か数字） |
| `name`          | ○    | 1〜80 文字                                                      |
| `version`       | ○    | semver（例: `0.1.0`）                                           |
| `entry`         | ○    | ZIP のルート直下にある `.js` か `.mjs` のファイル名             |
| `description`   |      | 500 文字まで                                                    |
| `author`        |      | 作者名                                                          |
| `homepage`      |      | `http://` か `https://` で始まる URL                            |
| `minAppVersion` |      | semver。アプリ本体がこれより古いとインストールできない          |
| `permissions`   |      | 下の表の権限名の配列                                            |

この表に無いフィールドや権限名があると、インストールに失敗します。

## 権限

`permissions` に書いた権限に応じて、使える API が増えます。権限は `ctx` 経由の呼び出しを絞るためのもので、サンドボックスではありません。

| 権限             | 使えるようになる API                                                                |
| ---------------- | ----------------------------------------------------------------------------------- |
| `net.fetch`      | `ctx.invoke('net.fetch', …)`                                                        |
| `library.read`   | `ctx.invoke` の `library.list` / `library.get` / `library.search` / `library.stats` |
| `settings.read`  | `ctx.settings.get`                                                                  |
| `settings.write` | `ctx.settings.set`                                                                  |
| `notify`         | `ctx.invoke('notify.toast', …)`                                                     |
| `player.control` | `ctx.player.play` などの再生操作                                                    |
| `commands`       | `ctx.commands.register`                                                             |

イベントの購読、`ctx.ui.toast`、`ctx.player.getState`、サイドバー・専用ページ・動画カードのメニュー・プレイヤーのボタン・設定項目の追加には、権限は要りません。

## API

エントリの JS は ES module で、`activate(ctx)` を export します（async でも構いません）。無効化やアンインストールのときに片付けが要るなら、`deactivate()` も export します。`ctx` で登録したもの（イベントの購読を含む）は、無効化のときにホストが外します。

```js
export async function activate(ctx) {
  ctx.ui.toast(`${ctx.manifest.name} を読み込みました`, 'ok');
  ctx.events.on('player:play', (ev) => ctx.log.info('再生開始', ev.videoId));
}
```

`?` の付いた項目は省略できます。

```ts
ctx.manifest                    // 自分の manifest.json の内容
ctx.log.info(...args)           // コンソールに [plugin:<id>] を付けて出す。warn / error も同じ

// イベント
ctx.events.on(name, handler)    // 購読する。戻り値の関数を呼ぶと解除
ctx.events.emit(name, payload)  // プラグイン同士の連絡用。ホストが出すイベントの名前は使えない

// 画面への追加
ctx.nav.addPage({ href, label })                                 // サイドバーに項目を足す
ctx.pages.register(subpath, render)                              // /plugin/<id>/<subpath> に専用ページを出す
ctx.items.addAction({ label, appliesTo?, handler })              // 動画カードの「⋯」メニューに項目を足す
ctx.player.addAction({ label, icon?, key?, handler })            // プレイヤーの操作バーにボタンを足す
ctx.commands.register({ id, title, hint?, keywords?, handler })  // コマンドパレット (Ctrl/⌘+K) に項目を足す
ctx.ui.toast(message, kind?)                                     // kind は 'info' | 'ok' | 'warn' | 'error'

// 設定
ctx.settings.register({ key, label, description?, kind, default, options?, min?, max?, step? })
ctx.settings.get(key)           // Promise<string | null>
ctx.settings.set(key, value)    // Promise<void>。value は文字列

// プレイヤー
ctx.player.getState()           // { videoId, currentTime, duration, paused, volume, muted, playbackRate }
ctx.player.play()               // ほかに pause() / toggle() / toggleMute()
ctx.player.seek(sec)            // ほかに setRate(rate) / setVolume(volume)

// Rust 側の機能を呼ぶ
ctx.invoke(action, payload?)    // Promise。使える action は次の節
```

- **専用ページ**: `render(el)` には空の要素が渡るので、中身を作って追加します。片付けが要るなら関数を返すと、ページを離れるときに呼ばれます。`subpath` に `''` を登録すると、登録の無いパスの受け皿になります。サイドバーから開けるようにするには、`ctx.nav.addPage` の `href` にそのページのパスを渡します。
- **動画カードのメニュー**: 検索結果、関連動画、ランキング、ライブラリ、視聴履歴、ユーザーの投稿動画一覧に出ます。`handler` と `appliesTo` には動画の情報（`contentId` が動画 ID。ほかに `title`、`thumbnailUrl`、`lengthSeconds`、`viewCounter` など）が渡ります。`appliesTo` を省くとすべての動画に出て、false を返した動画には出ません。
- **プレイヤーのボタン**: `icon` はボタンに出す文字（絵文字など）です。`key` にキーを 1 つ指定すると、アプリが使っていないキーに限ってショートカットになります。
- **コマンドパレット**: `id` は `app.` で始められません。
- **設定**: `key` は `plugin:<id>:` で始めます。`kind` は `'bool'` / `'number'` / `'select'` / `'text'` で、登録した項目は設定画面の「プラグイン」に出てユーザーが編集できます。値はすべて文字列で保存され（bool は `'true'` / `'false'`）、一度も保存されていなければ `get` は `null` を返します。`default` は画面に出す既定値で、保存はされません。
- **プレイヤー**: `getState()` は同期で、プレイヤーが開いていなければ `videoId` が `null` です。再生速度は 0.25〜4、音量は 0〜1 に丸められます。

引数の正確な型は [`src/lib/plugins/types.ts`](../src/lib/plugins/types.ts) の `PluginContext` にあります。

### `ctx.invoke` の action

| action           | payload                                       | 戻り値                                                                          |
| ---------------- | --------------------------------------------- | ------------------------------------------------------------------------------- |
| `net.fetch`      | `{ url, method?, headers?, body? }`           | `{ status, headers, bodyBase64 }`                                               |
| `library.list`   | `{ limit?, offset? }`                         | `{ items, totalCount, offset, limit }`（DL が新しい順）                         |
| `library.search` | `{ q?, tags?, uploaderId?, limit?, offset? }` | `library.list` と同じ形                                                         |
| `library.get`    | `{ videoId }`                                 | 動画 1 件。無ければ `null`                                                      |
| `library.stats`  | なし                                          | `{ totalVideos, totalDurationSec, totalComments, uniqueUploaders, uniqueTags }` |
| `notify.toast`   | `{ message, kind? }`                          | `null`                                                                          |

- ライブラリの動画は `{ videoId, title, durationSec, postedAt, downloadedAt, uploaderId, uploaderName, thumbnailUrl, tags }` の形です。日時は Unix 秒、`limit` は既定 50・最大 200 です。
- `notify.toast` の表示は `ctx.ui.toast` と同じです。こちらは `notify:toast` イベントとしてほかのプラグインにも届きます。
- `net.fetch` は次の制限つきです。
  - `https` のみ。`localhost` や、プライベート・ループバックなどの内部アドレスに解決されるホストには送れない。
  - リダイレクトは追わない（3xx はそのまま返る）。
  - メソッドは `GET` / `POST` / `PUT` / `PATCH` / `DELETE` / `HEAD`。`body` は文字列。
  - 送れるヘッダは `Accept`、`Accept-Language`、`Accept-Encoding`、`Cache-Control`、`Content-Type`、`If-Match`、`If-None-Match`、`If-Modified-Since`、`If-Unmodified-Since`、`User-Agent`、`Range`、`Referer` だけ。これ以外（`Authorization` や `Cookie` など）を含めるとエラーになる。
  - タイムアウトは 30 秒。レスポンスの本文が 10 MiB を超えるとエラーになる。

## ホストが出すイベント

| name                | payload                       | いつ                                           |
| ------------------- | ----------------------------- | ---------------------------------------------- |
| `player:play`       | `{ videoId, currentTime }`    | 再生が始まったとき                             |
| `player:pause`      | `{ videoId, currentTime }`    | 一時停止したとき（再生終了では出ない）         |
| `player:time`       | `{ videoId, currentTime }`    | 再生中、およそ 200 ms ごと                     |
| `player:ended`      | `{ videoId }`                 | 最後まで再生したとき（リピート再生中は出ない） |
| `download:start`    | `{ id, videoId }`             | ダウンロードが始まったとき                     |
| `download:complete` | `{ id, videoId }`             | ダウンロードが成功したとき                     |
| `download:error`    | `{ id, videoId, message }`    | ダウンロードが失敗・キャンセルされたとき       |
| `notify:toast`      | `{ pluginId, message, kind }` | プラグインが `notify.toast` を呼んだとき       |

`id` はダウンロードキューの項目の ID です。
