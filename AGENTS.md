# AGENTS.md

Rush is a small web browser: a Rust/Axum engine that proxies pages, a dependency-free frontend
(HTML/CSS/JS, no build step), and a native window (tao + wry) hosting that UI in the system webview.

## Commands

```bash
cargo build                 # debug build, with the window (needs GTK/WebKit on Linux)
cargo build --no-default-features   # headless engine only, no GTK/WebKit
cargo build --release       # optimized build
PORT=12000 cargo run        # run (data/ and static/ are resolved from the cwd)
cargo run -- --headless     # engine only, no window (same as RUSH_HEADLESS=1)
./run.sh                    # build release + run on $PORT (default 12000)
```

Linux needs the webview dev packages: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev`.
The window cannot be pixel-tested in a bare container: WebKitGTK renders nothing under Xvfb, so
verify behaviour through `xwininfo`/`wmctrl` (window titles track the page title) or by adding a
temporary `with_ipc_handler` probe that dumps `document.body.innerText`.

There is no test suite yet. Verify changes by hand against a running server:

```bash
curl localhost:12000/api/health
curl "localhost:12000/api/page?url=https%3A%2F%2Fexample.com%2F"
curl "localhost:12000/api/page?url=http%3A%2F%2F127.0.0.1%2F"   # must be rejected by the SSRF guard
```

## Layout

- `src/lib.rs` — Axum router, embedded `static/` assets (rust-embed), `serve()`, `start_background()`,
  the C entry point `rush_start_server()` for iOS and the JNI entry point for Android.
- `src/main.rs` — desktop app: logging (stderr, or `%APPDATA%\Rush\rush.log` on Windows because the
  exe has no console), `Config::from_env()`, and two modes. Default: start the engine on a background
  thread and show the window. `--headless`/`RUSH_HEADLESS=1`: engine only, optionally `--open` to
  launch the system browser. A positional argument (`rush-browser example.com`) becomes the first
  tab, delivered to the UI as `?open=` (handled in `boot()` in `app.js`).
- `src/gui.rs` — the window shell (tao + wry). One process owns the engine and every window; a
  second launch asks the running instance for a window via `POST /api/window` and exits, so windows
  never become competing writers of `history.json`. The event loop ends the process when the last
  window closes (`EventLoop::run` returns `!`, so `gui::run` only ever returns `Err`).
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
- `installer/linux/rush.desktop` + `rush.png` — desktop entry and icon shipped inside the Linux tarball.
- `scripts/make-macos-app.sh` — builds `Rush.app` (Info.plist, ad-hoc signature) around the binary.
- `build.rs` — embeds the icon and version resource into `rush-browser.exe` on Windows only.
- `.github/workflows/build.yml` — desktop matrix (7 targets), Android APK, unsigned iOS `.app`,
  Pages deployment, and tagged releases.

## Building every platform

```bash
cargo build --release                       # host app (window)
cargo build --release --no-default-features # engine only; used for musl, ARM and mobile builds
cargo build --release --lib --no-default-features  # cdylib + staticlib (mobile wrappers link these)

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
and the server binds loopback only, which also avoids the Windows Firewall prompt. Shortcuts launch
the exe with no arguments, which opens the Rush window directly (no `--open`, no system browser).

Verify the installer without a Windows machine, using a wine prefix that has i386 support:

```bash
export WINEPREFIX=/tmp/wineprefix && wine wineboot --init
wine dist/rush-setup.exe /S                     # silent install: core section only
ls "$WINEPREFIX/drive_c/Program Files/Rush"     # rush-browser.exe + uninstall.exe
grep -i rushbrowser "$WINEPREFIX/system.reg"    # uninstall, App Paths and Software\Rush entries
wine "C:\Program Files\Rush\uninstall.exe" /S  # removes files, shortcuts and registry keys
```

Cross targets (musl, aarch64-linux) and the mobile builds pass `--no-default-features`: WebKitGTK is
a system library, so a cross build would need a full ARM sysroot. Those artifacts are engine-only
and run with `--headless`. The macOS job wraps each binary in `Rush.app` (`dist/*.app.zip`).

macOS runners are the bottleneck: the `apple` job can sit queued for 15 minutes and then be
cancelled for lack of capacity. Rerun the failed job (`gh run rerun <id> --failed`) until a runner
picks it up; the Linux, Windows and Android jobs finish in a couple of minutes.

## Release flow

1. Green `build` run on `rush-browser` (all 8 jobs) — the `release` job copies artifacts from the
   newest green run, so a red build means nothing to publish.
2. `git tag -a vX.Y.Z && git push origin vX.Y.Z`; the tag run skips the build jobs and only
   publishes the release.
3. Rewrite the release body with `PATCH /repos/:owner/:repo/releases/:id` (Indonesian, first line
   noting it was written by an AI agent on the owner's behalf).

The PAT arrives in the user message, not in the environment: `GITHUB_TOKEN` and
`OH_GIT_CREDENTIAL_ACCESS_TOKEN_GITHUB` come back 401 here. Push with a one-shot credential helper
(`GIT_CONFIG_VALUE_0='!f() { echo username=antonocik; echo password=$GITPUSH_TOKEN; }; f'`) rather
than putting the token in the remote URL.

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
