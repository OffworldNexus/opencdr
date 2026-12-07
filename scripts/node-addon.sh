#!/usr/bin/env bash
# Builds the Node addon (the opencdr-node crate) and copies it to hosts/node/opencdr.node, where hosts/node/native.js
# loads it. Usage: scripts/node-addon.sh [dev|host]. `dev` (the default) is what `make fast-check` builds: a debug addon
# compiles its modules about 15 times slower than a release one, which is fine for the tests. `host` is the shipped
# profile (optimised, unwinding panics so the guard catches them); `make e2e-hosts` builds it. Needs the embedded modules
# (`make modules`) like every Rust build of the opencdr crate.
set -euo pipefail

profile=${1:-dev}
case $profile in
  dev) dir=debug ;;
  host) dir=host ;;
  *) echo "usage: node-addon.sh [dev|host]" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}

cargo build -p opencdr-node --locked --profile "$profile"

case $(uname -s) in
  Darwin) lib=libopencdr_node.dylib ;;
  MINGW* | MSYS* | CYGWIN*) lib=opencdr_node.dll ;;
  *) lib=libopencdr_node.so ;;
esac
cp "$target/$dir/$lib" hosts/node/opencdr.node
echo "node-addon ($profile): hosts/node/opencdr.node ($(stat -c %s hosts/node/opencdr.node) bytes)"
