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

- `src/main.rs` — Axum router: static files, `/api/health`, history and bookmark endpoints.
- `src/proxy.rs` — URL validation (no private/loopback targets, manual redirects), HTML rewriting
  (`<base>` injection, CSP meta stripping, click/submit shim), themed error page, favicon fetch + cache.
- `src/store.rs` — JSON persistence in `data/history.json` and `data/bookmarks.json`.
- `static/index.html`, `static/styles.css`, `static/app.js` — the whole UI (tabs, omnibox, panels,
  command palette, themes).

## Conventions

- UI copy is Indonesian; code and identifiers are English.
- Proxied pages run inside a same-origin iframe, so the frontend reads `document.title` and
  `<link rel="icon">` from the frame after `load`; the proxy exposes the resolved URL through
  `<meta name="rush-base">`.
- Keep the frontend free of build tooling: plain ES modules/scripts served by the Rust server.
- Anything that fetches a user-supplied URL must go through `proxy::validate` first.
