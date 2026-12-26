#!/bin/sh
# Tests du cœur Swift, sous Linux et sans Xcode. Ce qui demande un système Apple (épinglage,
# descellement, activités) est vérifié par le simulateur : voir .github/workflows/ios.yml.
# Un volume garde la compilation précédente ; le dépôt n'est lu qu'en lecture seule.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
cpus="$(nproc)"
[ "$cpus" -gt 3 ] && cpus=3
exec docker run --rm --cpus "$cpus" --memory 4g -v "$here:/ios:ro" -v relay-kit-build:/build -e RELAY_DEMO=/ios/Demo \
  -v "$here/../../releases:/releases:ro" -e RELAY_NOTES=/releases/notes.json \
  swift:6.3-noble sh -c 'mkdir -p /build/kit && rm -rf /build/kit/Sources /build/kit/Tests && cp -rp /ios/RelayKit/Package.swift /ios/RelayKit/Sources /ios/RelayKit/Tests /build/kit/ && cd /build/kit && swift test "$@"' sh "$@"
