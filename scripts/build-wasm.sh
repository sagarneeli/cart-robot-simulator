#!/usr/bin/env bash
# Builds the browser simulator into web/src/sim/pkg.
set -euo pipefail
cd "$(dirname "$0")/.."

# rustup's cargo reads rust-toolchain.toml and has the wasm32 target; a
# system-wide cargo may not.
if [ -x "$HOME/.cargo/bin/cargo" ]; then export PATH="$HOME/.cargo/bin:$PATH"; fi

cargo build --release -p sim-wasm --target wasm32-unknown-unknown

# The command must match the library version exactly.
version=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print }' Cargo.lock)
bindgen=.tools/bin/wasm-bindgen
if ! "$bindgen" --version 2>/dev/null | grep -qF "$version"; then
  cargo install wasm-bindgen-cli --version "$version" --locked --root .tools
fi

"$bindgen" --target web --out-dir web/src/sim/pkg \
  target/wasm32-unknown-unknown/release/sim_wasm.wasm
ls -l web/src/sim/pkg/sim_wasm_bg.wasm
