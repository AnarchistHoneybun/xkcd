#!/usr/bin/env bash
# Build the playground into web/www (pkg/ + fonts/). Serve web/www with any
# static file server, e.g.: python3 -m http.server -d web/www 8000
set -euo pipefail
cd "$(dirname "$0")"
wasm-pack build --target web --release --no-typescript --out-dir www/pkg --out-name xkcd_web
rm -f www/pkg/.gitignore www/pkg/package.json www/pkg/README.md
mkdir -p www/fonts
cp ../assets/fonts/xkcd-script.ttf ../assets/fonts/LICENSE-xkcd-script.txt www/fonts/
