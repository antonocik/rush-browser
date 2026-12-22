#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release
exec env PORT="${PORT:-12000}" ./target/release/rush-browser
