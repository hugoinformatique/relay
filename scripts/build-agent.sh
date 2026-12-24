#!/usr/bin/env bash
# Compile l'agent statique pour les deux architectures dans dist/agent/<arch>, tmux compris.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$RELAY_ROOT"
missing=()
for arch in x86_64 aarch64; do [ -x "dist/tmux/$arch" ] || missing+=("$arch"); done
[ ${#missing[@]} -eq 0 ] || scripts/build-tmux.sh "${missing[@]}"
cargo zigbuild --release --locked -p relay-agent \
    --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl
mkdir -p dist/agent
for arch in x86_64 aarch64; do
    install -m 755 "target/$arch-unknown-linux-musl/release/relay-agent" "dist/agent/$arch"
    echo "dist/agent/$arch : $(stat -c %s "dist/agent/$arch") octets, $(sha256sum <"dist/agent/$arch" | cut -c1-12)"
done
