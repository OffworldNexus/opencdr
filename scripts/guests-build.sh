#!/usr/bin/env bash
# Build the guest test modules into dist/guests (make guests; make rs-test runs it when the inputs changed).
#
#   scripts/guests-build.sh                    build every guest module (opencdr-testkit's build-guests binary)
#   scripts/guests-build.sh --inputs-sha256    print the SHA-256 of every input of the build (the Makefile stamp)
#
# The flags and features of each module live once, in crates/opencdr-testkit/src/lib.rs and artefacts.rs. The inputs
# are every Rust source and manifest under crates/ and tests/guests/ except the host (which no guest links), plus
# Cargo.lock, so any change to a guest's code or to the flags moves the stamp. Hashing is by content, never by mtime.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"

if [ "${1:-}" = "--inputs-sha256" ]; then
    {
        find crates tests/guests -path crates/opencdr-host -prune -o -type f \( -name '*.rs' -o -name Cargo.toml \) -print
        echo Cargo.toml
        echo Cargo.lock
    } | LC_ALL=C sort | xargs -d '\n' sha256sum | sha256sum | cut -d' ' -f1
    exit 0
fi

exec cargo run --quiet --locked -p opencdr-testkit --bin build-guests
