#!/usr/bin/env bash
# The pinned wasi-sdk 34 toolchain, shared by scripts/verifier-build.sh and scripts/c-guest.sh (ADR-0001 decision 9;
# docs/design/c-guest-build.md). Sourced, never run: sourcing it defines the pins and the functions below and does
# nothing else. The sourcing script defines `die` (print a message to stderr and exit non-zero).
#
# The archive is fetched once into a cache outside the repository (never under /tmp: tmpfs is RAM). Its SHA-256 is
# checked once per run, in each sdk_fetch call, and the check is fatal even on a cache hit. Each build unpacks the
# archive afresh, so no build reuses an earlier unpacking.

# The one fetch-and-verify helper of the recipe's pinned downloads.
. "$(dirname "${BASH_SOURCE[0]}")/pinned-fetch.sh"

# Pins. The SDK digest is the GitHub release asset digest of wasi-sdk-34 (x86_64 Linux tarball), also recorded in
# docs/research/2026-12-05-c-codecs-wasm.md. Changing a pin is a review item.
SDK_NAME="wasi-sdk-34.0-x86_64-linux"
SDK_URL="https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/${SDK_NAME}.tar.gz"
SDK_SHA256="b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4"
SDK_CLANG_ID="23.1.0-wasi-sdk"

# Shared by every script that uses the SDK; the verifier's own build files stay in its cache directory.
SDK_CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/wasi-sdk"

# Set by sdk_fetch (the verified archive) and sdk_unpack (the SDK directory of the last unpacking).
SDK_ARCHIVE=""
SDK_ROOT=""

# Ensures the verified archive is in $SDK_CACHE/dl and sets SDK_ARCHIVE. Downloads only when it is absent.
sdk_fetch() {
    SDK_ARCHIVE="$SDK_CACHE/dl/$SDK_NAME.tar.gz"
    fetch_pinned "$SDK_URL" "$SDK_SHA256" "$SDK_ARCHIVE"
}

# Unpacks the verified archive into the fresh directory $1 and sets SDK_ROOT to the SDK's directory in it.
sdk_unpack() {
    local dest="$1" version
    mkdir -p "$dest"
    tar -xzf "$SDK_ARCHIVE" -C "$dest" --no-same-owner || die "could not unpack $SDK_ARCHIVE"
    SDK_ROOT="$dest/$SDK_NAME"
    [ -x "$SDK_ROOT/bin/clang" ] || die "the unpacked SDK has no clang"
    version="$("$SDK_ROOT/bin/clang" --version)"
    case "$version" in
    *"$SDK_CLANG_ID"*) ;;
    *) die "$SDK_ROOT/bin/clang is not $SDK_CLANG_ID" ;;
    esac
}
