#!/usr/bin/env bash
# Installe l'outillage de compilation de l'agent dans .toolchain/, sans droits administrateur.
# Linux x86_64 seulement : sur Mac, scripts/build-mac.sh utilise le Rust de la machine.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$RELAY_ROOT"
[ "$(uname -sm)" = "Linux x86_64" ] || { echo "Prévu pour Linux x86_64." >&2; exit 1; }

mkdir -p .toolchain/bin .toolchain/dl
if [ ! -x "$CARGO_HOME/bin/rustup" ]; then
    curl -sSfL --retry 3 -o .toolchain/dl/rustup-init \
        https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-unknown-linux-gnu/rustup-init
    echo "dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13  .toolchain/dl/rustup-init" | sha256sum -c --quiet -
    chmod +x .toolchain/dl/rustup-init
    .toolchain/dl/rustup-init -y --no-modify-path --default-toolchain none
fi
# Installe la version et les cibles de rust-toolchain.toml.
rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install

if [ ! -x .toolchain/py/bin/cargo-zigbuild ]; then
    python3 -m pip install --quiet --no-deps --require-hashes --only-binary :all: \
        --target .toolchain/py -r scripts/toolchain.txt
fi
ln -sf ../py/bin/cargo-zigbuild .toolchain/bin/cargo-zigbuild
printf '#!/bin/sh\nexec "%s" "$@"\n' "$RELAY_ROOT/.toolchain/py/ziglang/zig" >.toolchain/bin/zig
chmod +x .toolchain/bin/zig
echo "$(rustc --version), zig $(zig version), $(cargo-zigbuild --version)"
