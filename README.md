# Re:NNDD

<!-- Build / CI -->

[![CI](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/ci.yml)
[![CodeQL](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/codeql.yml/badge.svg?branch=main)](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/codeql.yml)
[![Security audit](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/security.yml/badge.svg?branch=main)](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/security.yml)
[![Release](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/release.yml/badge.svg)](https://github.com/abeshinzo78/Re-NNDD/actions/workflows/release.yml)

<!-- Tech stack -->

[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust stable / edition 2021](https://img.shields.io/badge/Rust-stable%20%2F%20edition%202021-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Svelte 5](https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white)](https://svelte.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-7-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8-646CFF?logo=vite&logoColor=white)](https://vitejs.dev/)
[![SQLite](https://img.shields.io/badge/SQLite-bundled-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![Node.js 22.13+](https://img.shields.io/badge/Node.js-22.13%2B-339933?logo=nodedotjs&logoColor=white)](https://nodejs.org/)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey)](#インストール)

<!-- Quality -->

[![License: MIT](https://img.shields.io/github/license/abeshinzo78/Re-NNDD?color=blue)](./LICENSE)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success?logo=rust&logoColor=white)](./Cargo.toml)
[![clippy: deny warnings](https://img.shields.io/badge/clippy-deny%20warnings-orange?logo=rust&logoColor=white)](https://github.com/rust-lang/rust-clippy)
[![rustfmt](https://img.shields.io/badge/code%20style-rustfmt-000000?logo=rust&logoColor=white)](./rustfmt.toml)
[![ESLint](https://img.shields.io/badge/lint-ESLint-4B32C3?logo=eslint&logoColor=white)](./eslint.config.js)
[![Prettier](https://img.shields.io/badge/code%20style-Prettier-F7B93E?logo=prettier&logoColor=black)](./.prettierrc)
[![cargo-deny](https://img.shields.io/badge/audit-cargo--deny-orange?logo=rust&logoColor=white)](./deny.toml)
[![Dependabot](https://img.shields.io/badge/deps-Dependabot-025E8C?logo=dependabot&logoColor=white)](./.github/dependabot.yml)
[![Tests: Vitest](https://img.shields.io/badge/tests-Vitest-6E9F18?logo=vitest&logoColor=white)](https://vitest.dev/)

<!-- Repo info -->

[![Last commit](https://img.shields.io/github/last-commit/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD/commits/main)
[![Issues](https://img.shields.io/github/issues/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD/issues)
[![Pull requests](https://img.shields.io/github/issues-pr/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD/pulls)
[![Stars](https://img.shields.io/github/stars/abeshinzo78/Re-NNDD?style=flat)](https://github.com/abeshinzo78/Re-NNDD/stargazers)
[![Contributors](https://img.shields.io/github/contributors/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD/graphs/contributors)
[![Repo size](https://img.shields.io/github/repo-size/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD)
[![Top language](https://img.shields.io/github/languages/top/abeshinzo78/Re-NNDD)](https://github.com/abeshinzo78/Re-NNDD)

<!-- External -->

[![DeepWiki](https://img.shields.io/badge/DeepWiki-abeshinzo78%2FRe--NNDD-blue.svg?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACwAAAAyCAYAAAAnWDnqAAAAAXNSR0IArs4c6QAAA05JREFUaEPtmUtyEzEQhtWTQyQLHNak2AB7ZnyXZMEjXMGeK/AIi+QuHrMnbChYY7MIh8g01fJoopFb0uhhEqqcbWTp06/uv1saEDv4O3n3dV60RfP947Mm9/SQc0ICFQgzfc4CYZoTPAswgSJCCUJUnAAoRHOAUOcATwbmVLWdGoH//PB8mnKqScAhsD0kYP3j/Yt5LPQe2KvcXmGvRHcDnpxfL2zOYJ1mFwrryWTz0advv1Ut4CJgf5uhDuDj5eUcAUoahrdY/56ebRWeraTjMt/00Sh3UDtjgHtQNHwcRGOC98BJEAEymycmYcWwOprTgcB6VZ5JK5TAJ+fXGLBm3FDAmn6oPPjR4rKCAoJCal2eAiQp2x0vxTPB3ALO2CRkwmDy5WohzBDwSEFKRwPbknEggCPB/imwrycgxX2NzoMCHhPkDwqYMr9tRcP5qNrMZHkVnOjRMWwLCcr8ohBVb1OMjxLwGCvjTikrsBOiA6fNyCrm8V1rP93iVPpwaE+gO0SsWmPiXB+jikdf6SizrT5qKasx5j8ABbHpFTx+vFXp9EnYQmLx02h1QTTrl6eDqxLnGjporxl3NL3agEvXdT0WmEost648sQOYAeJS9Q7bfUVoMGnjo4AZdUMQku50McDcMWcBPvr0SzbTAFDfvJqwLzgxwATnCgnp4wDl6Aa+Ax283gghmj+vj7feE2KBBRMW3FzOpLOADl0Isb5587h/U4gGvkt5v60Z1VLG8BhYjbzRwyQZemwAd6cCR5/XFWLYZRIMpX39AR0tjaGGiGzLVyhse5C9RKC6ai42ppWPKiBagOvaYk8lO7DajerabOZP46Lby5wKjw1HCRx7p9sVMOWGzb/vA1hwiWc6jm3MvQDTogQkiqIhJV0nBQBTU+3okKCFDy9WwferkHjtxib7t3xIUQtHxnIwtx4mpg26/HfwVNVDb4oI9RHmx5WGelRVlrtiw43zboCLaxv46AZeB3IlTkwouebTr1y2NjSpHz68WNFjHvupy3q8TFn3Hos2IAk4Ju5dCo8B3wP7VPr/FGaKiG+T+v+TQqIrOqMTL1VdWV1DdmcbO8KXBz6esmYWYKPwDL5b5FA1a0hwapHiom0r/cKaoqr+27/XcrS5UwSMbQAAAABJRU5ErkJggg==)](https://deepwiki.com/abeshinzo78/Re-NNDD)
[![Ask Zread](https://img.shields.io/badge/Ask_Zread-_.svg?style=flat&color=00b0aa&labelColor=000000&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB3aWR0aD0iMTYiIGhlaWdodD0iMTYiIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0ibm9uZSIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj4KPHBhdGggZD0iTTQuOTYxNTYgMS42MDAxSDIuMjQxNTZDMS44ODgxIDEuNjAwMSAxLjYwMTU2IDEuODg2NjQgMS42MDE1NiAyLjI0MDFWNC45NjAxQzEuNjAxNTYgNS4zMTM1NiAxLjg4ODEgNS42MDAxIDIuMjQxNTYgNS42MDAxSDQuOTYxNTZDNS4zMTUwMiA1LjYwMDEgNS42MDE1NiA1LjMxMzU2IDUuNjAxNTYgNC45NjAxVjIuMjQwMUM1LjYwMTU2IDEuODg2NjQgNS4zMTUwMiAxLjYwMDEgNC45NjE1NiAxLjYwMDFaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik00Ljk2MTU2IDEwLjM5OTlIMi4yNDE1NkMxLjg4ODEgMTAuMzk5OSAxLjYwMTU2IDEwLjY4NjQgMS42MDE1NiAxMS4wMzk5VjEzLjc1OTlDMS42MDE1NiAxNC4xMTM0IDEuODg4MSAxNC4zOTk5IDIuMjQxNTYgMTQuMzk5OUg0Ljk2MTU2QzUuMzE1MDIgMTQuMzk5OSA1LjYwMTU2IDE0LjExMzQgNS42MDE1NiAxMy43NTk5VjExLjAzOTlDNS42MDE1NiAxMC42ODY0IDUuMzE1MDIgMTAuMzk5OSA0Ljk2MTU2IDEwLjM5OTlaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik0xMy43NTg0IDEuNjAwMUgxMS4wMzg0QzEwLjY4NSAxLjYwMDEgMTAuMzk4NCAxLjg4NjY0IDEwLjM5ODQgMi4yNDAxVjQuOTYwMUMxMC4zOTg0IDUuMzEzNTYgMTAuNjg1IDUuNjAwMSAxMS4wMzg0IDUuNjAwMUgxMy43NTg0QzE0LjExMTkgNS42MDAxIDE0LjM5ODQgNS4zMTM1NiAxNC4zOTg0IDQuOTYwMVYyLjI0MDFDMTQuMzk4NCAxLjg4NjY0IDE0LjExMTkgMS42MDAxIDEzLjc1ODQgMS42MDAxWiIgZmlsbD0iI2ZmZiIvPgo8cGF0aCBkPSJNNCAxMkwxMiA0TDQgMTJaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik00IDEyTDEyIDQiIHN0cm9rZT0iI2ZmZiIgc3Ryb2tlLXdpZHRoPSIxLjUiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIvPgo8L3N2Zz4K&logoColor=ffffff)](https://zread.ai/abeshinzo78/Re-NNDD)

ニコニコ動画を見て、手元に保存して、あとから見返すためのデスクトップアプリです。動画といっしょにコメントも保存するので、オフラインでもコメント付きで再生できます。

ニコニコ動画専用クライアント NNDD の精神的後継を目指して、Tauri 2 + Rust + Svelte 5 で作っています。

![コメント付きで動画を再生している Re:NNDD の画面](docs/assets/re-nndd-screenshots/dark/25-player-comments-2.png)

- ダウンロード: [Releases](https://github.com/abeshinzo78/Re-NNDD/releases/latest)
- ほかの画面: [スクリーンショット付きの紹介ページ](https://abeshinzo78.github.io/Re-NNDD/)
- 質問・不具合の報告: [Discord](https://discord.gg/cDhnfZ6HMa) / [Issues](https://github.com/abeshinzo78/Re-NNDD/issues)

> [!NOTE]
> 開発途中のソフトです。niconico 側の仕様変更で、再生やダウンロードが急に動かなくなることがあります。株式会社ドワンゴとは関係のない、非公式のクライアントです。

## インストール

[Releases](https://github.com/abeshinzo78/Re-NNDD/releases/latest) から、OS に合ったファイルを選んでください。

| OS                     | ファイル名の末尾                              |
| ---------------------- | --------------------------------------------- |
| Windows (x64)          | `x64-setup.exe` または `x64_en-US.msi`        |
| macOS (Apple シリコン) | `aarch64.dmg`                                 |
| macOS (Intel)          | `x64.dmg`                                     |
| Linux (x86_64)         | `amd64.deb` / `x86_64.rpm` / `amd64.AppImage` |

- 動画の保存に使う yt-dlp と ffmpeg は同梱しているので、別に入れる必要はありません。
- コード署名はしていないため、初回の起動時に OS の警告が出ることがあります。
- アプリ本体を自動で更新する仕組みはありません。新しい版は Releases から入れ直してください。

## 使いはじめる

1. **見る**: 「ランキング」か「検索」から動画を開くと、コメント付きで再生が始まります。公開されている動画は、ログインしなくても見られます。
2. **ログインする**: 設定 → アカウント →「ブラウザでログイン」で、ニコニコのログインページが別ウィンドウで開きます。二段階認証や外部アカウントでのログインもそのまま使えます。うまくいかないときは、`user_session` Cookie を直接入力することもできます。
3. **保存する**: 動画ページの「ライブラリに DL」で、動画とその時点のコメントを保存します。保存した動画は「ローカル」に並び、ネットワークなしでもコメント付きで再生できます。

## できること

### 探す

- **検索**: キーワードでタイトル・説明文・タグを検索して、再生数や投稿日時などで並び替えます。検索エンジンは、スナップショット検索 API と nvapi を切り替えられます。
- **ランキング**: ジャンル別・期間別のランキングと、ショート動画のランキング。
- **ユーザー・チャンネル**: ユーザーの投稿動画・マイリスト・シリーズと、チャンネルの投稿動画の一覧。ログイン中は、自分の非公開マイリストも開けます。
- **動画ページ**: 投稿者、シリーズの前後の動画、同じタグの動画、関連動画へ移れます。
- **NG ルール**: 動画のタイトル・投稿者・タグ・コメント本文などを、完全一致・部分一致・正規表現で指定して、検索結果・ランキング・コメントから隠します。JSON / CSV の読み込みと、JSON の書き出しができます。

### 見る

- **プレイヤー**: 再生速度の変更、A-B リピート、コマ送り、ミニプレイヤー、続きから再生。オンライン再生では画質を切り替えられます。
- **コメント**: [niconicomments](https://github.com/xpadev-net/niconicomments) による公式プレイヤー互換の描画。Flash 時代のコメントを当時風に描くモードもあります。コメント一覧からは、そのコメントの位置へ移動できます。
- **シーンサムネイル**: シークバーにマウスを乗せると、その位置の場面を表示します（ログイン中のオンライン再生のみ）。
- **スクリーンショット**: 表示中のコメントごと PNG で保存します。
- **連続再生**: マイリスト、シリーズ、投稿動画の一覧、ライブラリの検索結果などを順に再生します。
- **視聴履歴**: アプリで開いた動画を一覧・検索・削除できます。オンライン再生を始めたときは、ニコニコ側の視聴履歴（ログイン中）と再生数にも記録します。ニコニコ側への記録は設定で OFF にできます。

### 保存する・見返す

- **ダウンロード**: yt-dlp と ffmpeg で MP4 として保存し、メタデータとサムネイルを埋め込みます。検索結果・ランキング・関連動画・動画ページから、ワンクリックで保存を始められます。進み具合の確認とキャンセルは「ダウンロード」でできます。
- **yt-dlp の更新**: niconico の仕様変更に追従できるように、アプリの更新を待たずに yt-dlp だけを入れ替えられます（安定版 / nightly）。
- **ライブラリ検索**: タイトル・タグ・保存したコメントをキーワードで探し、タグ・投稿者・解像度・再生時間・ショートで絞り込んで並び替えます。本数や総再生時間、よく付くタグなどの集計も見られます。
- **コメントの横断検索**: 保存したコメントを全動画から探し、見つけたコメントの位置から再生します。
- **コメントスナップショット**: コメントを取り直して複数の時点を残し、切り替え・メモ・削除ができます。
- **焼き込みエクスポート**: コメントを映像に焼き込んだ MP4 を書き出します。解像度・FPS・切り抜く範囲などを指定できます。
- **プレイリスト**: アプリ内に保存するマイリストと、検索条件を保存しておいて開くたびに検索し直すスマートプレイリスト。

### ニコニコ連携（オプション）

設定の「ニコニコ連携」で ON にしたものだけが動きます。既定はすべて OFF です。

- ニコニコ側の NG 設定（コメント・ユーザー ID）を、アプリの NG ルールへ取り込む（ニコニコ側は変更しません）
- 再生位置をニコニコの視聴履歴へ保存する（プレミアム会員は、ニコニコ側に保存された続きの位置からも再生できます）
- 検索キーワードのサジェスト
- 動画ページにコンテンツツリー（親作品・子作品）を表示する

### カスタマイズ

- **テーマ**: ダーク / ニコニコクラシック。
- **コマンドパレット**: `Ctrl` + `K`（macOS は `⌘` + `K`）で、画面の移動やテーマの切り替えができます。
- **プラグイン**: JavaScript で、サイドバーのページ、動画カードのメニュー、プレイヤーのボタン、コマンドパレットの項目などを足せます。作り方は [プラグイン開発ガイド](./docs/plugins.md) を、サンプルは [`examples/plugins/`](./examples/plugins/) を見てください。

## キーボード操作

動画ページで使えます。

| キー            | 動作                                                |
| --------------- | --------------------------------------------------- |
| `Space`         | 再生 / 一時停止                                     |
| `←` / `→`       | 5 秒戻る / 進む（`Shift` で 1 秒、`Ctrl` で 30 秒） |
| `↑` / `↓`       | 音量を上げる / 下げる                               |
| `,` / `.`       | 1 コマ（1/30 秒）戻る / 進む                        |
| `0`〜`9`        | 動画の 0%〜90% の位置へ移動                         |
| `C`             | コメントの表示 / 非表示                             |
| `M`             | ミュート                                            |
| `F`             | 全画面（`Esc` で解除）                              |
| `P`             | ミニプレイヤー                                      |
| `I` / `O` / `L` | A 点 / B 点 / 区間リピートの ON・OFF                |

## データの保存場所

ライブラリや設定は、OS のアプリデータ用フォルダに保存します。実際のパスは、設定の「アプリ情報」で確認できます。

| OS      | 場所                                                    |
| ------- | ------------------------------------------------------- |
| Windows | `%APPDATA%\in.yajuvideo.nndd-next\`                     |
| macOS   | `~/Library/Application Support/in.yajuvideo.nndd-next/` |
| Linux   | `~/.local/share/in.yajuvideo.nndd-next/`                |

- `library.db`: 動画の情報、保存したコメント、設定、ログイン情報（`user_session`）を入れた SQLite のデータベース。ログイン情報を含むので、人に渡さないでください。
- `videos/<動画 ID>/`: 保存した動画（`video.mp4`）、サムネイル、説明文
- `exports/`: 焼き込みエクスポートの既定の出力先
- `plugins/`: インストールしたプラグイン
- `bin/`: アプリ内で更新した yt-dlp

マイリスト、スマートプレイリスト、NG ルール、視聴履歴は、WebView のローカルストレージに保存します（`library.db` には入りません）。

## 開発

### 必要なもの

- Rust（stable）
- Node.js 24（CI と同じ版。22.13 以降でも動きます）
- OS ごとの Tauri の依存パッケージ。Windows / macOS は [Tauri の Prerequisites](https://tauri.app/start/prerequisites/) を見てください。Debian / Ubuntu 系では次を入れます。

  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
    libayatana-appindicator3-dev librsvg2-dev libgtk-3-dev libssl-dev build-essential pkg-config patchelf
  ```

### セットアップ

```bash
npm install
npm run fetch-binaries
```

`npm run fetch-binaries` は、yt-dlp と ffmpeg を `src-tauri/binaries/` に置きます。取得する版と SHA-256 は [`scripts/fetch-binaries/sidecars.json`](./scripts/fetch-binaries/sidecars.json) で固定しています。Rust 側は、この 2 つが無いとビルドできません。

- PATH 上の yt-dlp / ffmpeg を使うときは `npm run fetch-binaries -- --system`
- 版を上げるときは、`sidecars.json` の URL を書き換えてから `npm run fetch-binaries -- --update-hashes`

### 実行とビルド

```bash
npm run tauri:dev     # アプリを開発モードで起動する
npm run dev           # 画面だけをブラウザで確認する（Rust 側の機能は動かない）
npm run tauri:build   # 配布用のバンドルを作る
```

### テスト

CI（[`ci.yml`](./.github/workflows/ci.yml)）が走らせる主な検査です。

```bash
npx prettier --check .
npm run lint
npm run check   # svelte-check + TypeScript 7（ネイティブ版）による型検査
npm test        # Vitest

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`src-tauri/tests/*_live.rs` は、niconico などの実サービスへ接続するテストです。既定では実行されません。ログインが要るものには、`user_session` を環境変数で渡します。

```bash
NNDD_TEST_COOKIE='user_session=user_session_...' \
  cargo test --workspace --test niconico_watch_live --test niconico_lists_live -- --ignored --test-threads=1
```

実アプリを起動して動かす E2E テストもあります。X サーバ経由で動かすので、Linux 専用です。Ubuntu 26.04 以降では、`webkit2gtk-driver` の代わりに `webkitgtk-webdriver` を入れます。

```bash
sudo apt-get install -y webkit2gtk-driver xvfb
cargo install tauri-driver --locked   # 初回のみ
npx tauri build --debug --no-bundle
NO_VITE=1 xvfb-run -a npm run test:e2e
```

### 構成

```text
src/                  フロントエンド（SvelteKit）。routes/ が画面、lib/ が部品とロジック
src-tauri/src/
  api/                niconico との通信
  commands/           フロントエンドから呼ぶ Tauri コマンド
  downloader/         yt-dlp / ffmpeg の実行、yt-dlp の更新、コメントの焼き込み
  library/            SQLite のライブラリ（スキーマ、検索、ダウンロードキュー、設定）
  plugins/            プラグインのインストールと権限の確認
  local_server.rs     保存した動画を配信する内蔵 HTTP サーバー
scripts/              サイドカーの取得など、開発用のスクリプト
examples/plugins/     プラグインのサンプル
tests/e2e/            実アプリを動かす E2E テスト
docs/                 紹介ページ（GitHub Pages）とプラグイン開発ガイド
```

- niconico の API との通信は Rust 側に集め、画面からは Tauri コマンド経由で呼びます。
- 動画の情報・コメント・ダウンロードキュー・設定は、SQLite のデータベース 1 つ（`library.db`）に入れます。
- ダウンロードは、サイドカーとして同梱した yt-dlp と ffmpeg に任せます。
- 保存した動画は、内蔵の HTTP サーバーから Range 付きで配信して再生します。WebKitGTK の `<video>` でシークを正しく動かすためです。
- Rust では `unsafe` を禁止し、clippy の `unwrap_used` / `expect_used` / `panic` をエラーにしています。

### リリース

`package.json`、`Cargo.toml`、`src-tauri/tauri.conf.json` の `version` を同じ値に上げて main に入れると、[`auto-release.yml`](./.github/workflows/auto-release.yml) がタグ `vX.Y.Z` を作り、[`release.yml`](./.github/workflows/release.yml) が各 OS 向けのバンドルをビルドして Release を公開します。プレリリースを出すときは、`release.yml` を手動で実行します。

## 謝意

NNDD オリジナルの著者 MineAP 氏に深く敬意を表します。  
本プロジェクトは MineAP 氏の MIT ライセンス NNDD を起点に、現代的なスタックで再実装するものです。

## ライセンス

[MIT](./LICENSE)。同梱している yt-dlp と ffmpeg は、それぞれのライセンスで配布されています。
