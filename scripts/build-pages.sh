#!/usr/bin/env bash
# Assembles a static build of the Rush UI for GitHub Pages.
# Pages cannot run the Rust proxy, so the build flips the frontend into static
# mode: pages load in the iframe directly and history/bookmarks live in
# localStorage.
set -euo pipefail
cd "$(dirname "$0")/.."

out="${OUT_DIR:-_site}"
rm -rf "$out"
mkdir -p "$out"

cp static/index.html static/styles.css static/app.js "$out"/
cat > "$out/mode.js" <<'JS'
window.RUSH_MODE = "static";
JS
touch "$out/.nojekyll"

python3 - "$out/index.html" <<'PY'
import sys

path = sys.argv[1]
html = open(path, encoding="utf-8").read()
if 'src="mode.js"' not in html:
    html = html.replace('<script src="app.js"></script>',
                        '<script src="mode.js"></script>\n<script src="app.js"></script>')
open(path, "w", encoding="utf-8").write(html)
PY

echo "built $out"
ls -1 "$out"
