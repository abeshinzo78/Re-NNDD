#!/usr/bin/env bash
# yt-dlp / ffmpeg の取得は scripts/fetch-binaries/main.mjs (npm run fetch-binaries) が行う。
# このファイルは従来どおり `bash scripts/fetch-binaries.sh [--system]` でも動かせるようにするための入口。
set -euo pipefail
exec node "$(dirname "${BASH_SOURCE[0]}")/fetch-binaries/main.mjs" "$@"
