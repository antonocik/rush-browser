# AGENTS.md

Rush is a small web browser shell: a Rust/Axum backend that proxies pages, plus a dependency-free
frontend (HTML/CSS/JS, no build step).

## Commands

```bash
cargo build                 # debug build
cargo build --release       # optimized build
PORT=12000 cargo run        # run (data/ and static/ are resolved from the cwd)
./run.sh                    # build release + run on $PORT (default 12000)
```

There is no test suite yet. Verify changes by hand against a running server:

```bash
curl localhost:12000/api/health
curl "localhost:12000/api/page?url=https%3A%2F%2Fexample.com%2F"
curl "localhost:12000/api/page?url=http%3A%2F%2F127.0.0.1%2F"   # must be rejected by the SSRF guard
```

## Layout

- `src/lib.rs` — Axum router, embedded `static/` assets (rust-embed), `serve()`, `start_background()`,
  the C entry point `rush_start_server()` for iOS and the JNI entry point for Android.
- `src/main.rs` — desktop binary: logging, `Config::from_env()`, `serve_with()`; `--open` (or
  `RUSH_OPEN=1`) launches the system browser once the socket is bound.
- `src/proxy.rs` — URL validation (no private/loopback targets, manual redirects), HTML rewriting
  (`<base>` injection, CSP meta stripping, click/submit shim), themed error page, favicon fetch + cache.
- `src/store.rs` — JSON persistence in `history.json` and `bookmarks.json`, under `RUSH_DATA_DIR`.
- `static/index.html`, `static/styles.css`, `static/app.js` — the whole UI (tabs, omnibox, panels,
  command palette, themes).
- `mobile/android/` — Kotlin `MainActivity` hosting a WebView; `cargo ndk` drops `librush_browser.so`
  into `app/src/main/jniLibs/` (git-ignored).
- `mobile/ios/` — XcodeGen project (`project.yml`) with a SwiftUI `WKWebView` shell linked against
  `target/aarch64-apple-ios/release/librush_browser.a`.
- `scripts/build-pages.sh` — assembles `_site/` for the GitHub Pages demo.
- `scripts/make-icon.py` — regenerates `installer/windows/rush.ico` (pure Python, no Pillow).
- `installer/windows/rush.nsi` — NSIS installer used by CI for the Windows x64/arm64 setup exes.
- `build.rs` — embeds the icon and version resource into `rush-browser.exe` on Windows only.
- `.github/workflows/build.yml` — desktop matrix (7 targets), Android APK, unsigned iOS `.app`,
  Pages deployment, and tagged releases.

## Building every platform

```bash
cargo build --release                       # host desktop binary
cargo build --release --lib                 # cdylib + staticlib (mobile wrappers link these)

# Android
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o mobile/android/app/src/main/jniLibs build --release --lib
(cd mobile/android && gradle assembleDebug)

# iOS (macOS only)
cargo build --release --target aarch64-apple-ios --lib
(cd mobile/ios && xcodegen generate && xcodebuild -scheme Rush -sdk iphoneos -configuration Release CODE_SIGNING_ALLOWED=NO build)
```

The crate is both a library and a binary, so `crate-type` stays `["rlib", "cdylib", "staticlib"]`
— dropping `staticlib` breaks the iOS link and dropping `cdylib` breaks `cargo ndk`.

Link the iOS target against `librush_browser.a` by path, never with `-lrush_browser`: the same
`cargo build --lib` run also emits `librush_browser.dylib`, and the linker prefers it, which puts
the engine outside the `.app` and makes the binary launch-fail on device.

## Windows installer

`installer/windows/rush.nsi` is plain NSIS (no plugins beyond the bundled `nsExec`). CI runs it on
both Windows matrix rows and uploads `rush-<version>-windows-{x64,arm64}-setup.exe`; releases pick
them up through the `dist/**/*.exe` glob.

```bash
makensis -DVERSION=0.1.1 -DARCH=x64 -DPAYLOAD=target/release \
  -DOUTFILE=dist/rush-setup.exe -DICONFILE=installer/windows/rush.ico installer/windows/rush.nsi
```

The installer is per-machine (`$PROGRAMFILES64\Rush`), so anything it writes has to stay out of the
install directory: user data lives in `%APPDATA%\Rush` (see `default_data_dir()` in `src/lib.rs`)
and the server binds loopback only, which also avoids the Windows Firewall prompt. Shortcuts pass
`--open` so the browser opens on click.

Verify the installer without a Windows machine, using a wine prefix that has i386 support:

```bash
export WINEPREFIX=/tmp/wineprefix && wine wineboot --init
wine dist/rush-setup.exe /S                     # silent install: core section only
ls "$WINEPREFIX/drive_c/Program Files/Rush"     # rush-browser.exe + uninstall.exe
grep -i rushbrowser "$WINEPREFIX/system.reg"    # uninstall, App Paths and Software\Rush entries
wine "C:\Program Files\Rush\uninstall.exe" /S  # removes files, shortcuts and registry keys
```

macOS runners are the bottleneck: the `apple` job can sit queued for 15 minutes and then be
cancelled for lack of capacity. Rerun the failed job (`gh run rerun <id> --failed`) until a runner
picks it up; the Linux, Windows and Android jobs finish in a couple of minutes.

## Frontend modes

`app.js` runs in two modes. Server mode (default) proxies pages through `/api/page` and persists
history/bookmarks through `/api/*`. Static mode is switched on by `window.RUSH_MODE = "static"`
(injected by `scripts/build-pages.sh`) for the GitHub Pages demo: pages load in the iframe directly,
history/bookmarks live in `localStorage`, and favicons come from DuckDuckGo. Every new API call needs
both implementations.

## Conventions

- UI copy is Indonesian; code and identifiers are English.
- Proxied pages run inside a same-origin iframe, so the frontend reads `document.title` and
  `<link rel="icon">` from the frame after `load`; the proxy exposes the resolved URL through
  `<meta name="rush-base">`.
- Keep the frontend free of build tooling: plain ES modules/scripts served by the Rust server.
- Anything that fetches a user-supplied URL must go through `proxy::validate` first.
