#!/usr/bin/env bash
# The committed recipe for C-backed guests (ADR-0001 decision 9; docs/design/c-guest-build.md; #124).
#
#   make c-guest                              two clean builds of the probe, checked: dist/c-guest/probe.wasm
#   bash scripts/c-guest.sh                   the same (what `make c-guest` runs)
#   bash scripts/c-guest.sh sources           fetch and verify the pinned libjpeg-turbo and libwebp tarballs (not in make check)
#   bash scripts/c-guest.sh --inputs-sha256   the SHA-256 of every input of the build (the Makefile stamp)
#
# The probe (scripts/c-guest/probe.c and stubs.c) is a decoder-role module of the recipe's layout: it imports
# opencdr.read and opencdr.write and nothing else, exports opencdr_decode, and links the libc subset a codec uses. It
# is never run through the pipeline; the shape check (scripts/wasm_check.py --role c-decoder) and the host's load check
# (crates/opencdr-host/tests/wall_2_c_probe_load_check.rs) are its tests.
#
# Pipeline: the pinned wasi-sdk (scripts/wasi-sdk.sh) is fetched once into the cache and checked by SHA-256. Each build
# unpacks it afresh into a new work directory, copies the sources there, compiles each one for wasm32-wasip1, links
# with no imports beyond the ABI, and runs the shape check. Two builds run; their hashes must match before anything
# is copied to dist/c-guest. The network is used only for the SDK and, in `sources`, for the library tarballs.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$REPO/dist/c-guest"
SRC="$REPO/scripts/c-guest"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/c-guest"
# The output name is a constant: the survey found that renaming a module changes its bytes (research note, "Reproducibility").
NAME=probe.wasm
PROBE_SOURCES=(probe.c stubs.c)
# The build directory of the current run, removed on exit whatever the outcome.
WORK=""

export SOURCE_DATE_EPOCH=0

die() {
    echo "c-guest: $*" >&2
    exit 1
}

# shellcheck source=wasi-sdk.sh
. "$REPO/scripts/wasi-sdk.sh"

# The one table of the libraries `sources` fetches: name | version | URL | SHA-256 of the tarball, from
# docs/research/2026-12-05-c-codecs-wasm.md. The probe links neither; the JPEG and WebP guests (#28, #30) will.
LIBRARIES=(
    "libjpeg-turbo|3.2.1|https://github.com/libjpeg-turbo/libjpeg-turbo/archive/refs/tags/3.2.1.tar.gz|6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13"
    "libwebp|1.6.0|https://github.com/webmproject/libwebp/archive/refs/tags/v1.6.0.tar.gz|93a852c2b3efafee3723efd4636de855b46f9fe1efddd607e1f42f60fc8f2136"
)

# The one table of the flags. Every C guest takes these; a guest adds none of its own.
#   -mno-simd128, -mno-atomics: no SIMD and no threads (the host's engine refuses both proposals anyway).
#   No exception flags: C has no exceptions, and wasm exceptions are not enabled.
#   The link has no entry point (reactor model), exports only the entry point it names, and declares a fixed memory cap.
CFLAGS=(-O2 -DNDEBUG -ffunction-sections -fdata-sections -mno-simd128 -mno-atomics)
LDFLAGS=(
    -mexec-model=reactor
    -Wl,--no-entry
    -Wl,--gc-sections
    -Wl,--strip-all
    -Wl,--initial-memory=1048576
    -Wl,--max-memory=268435456
    -Wl,-z,stack-size=65536
    -Wl,--export-if-defined=opencdr_decode
)
WARNINGS=(-Wall -Wextra -Werror)

on_exit() {
    local status=$?
    if [ -n "$WORK" ]; then
        rm -rf "$WORK"
    fi
    if [ "$status" -ne 0 ]; then
        rm -f "$OUT/$NAME" "$OUT/.inputs.sha256"
    fi
}

# The SHA-256 of the build's inputs (one line). The Makefile's stamp is rewritten from it, so a content change, never
# a timestamp, decides whether the module is rebuilt.
inputs_sha256() {
    (cd "$REPO" && {
        find scripts/c-guest -type f
        printf '%s\n' scripts/c-guest.sh scripts/wasi-sdk.sh scripts/pinned-fetch.sh scripts/wasm_check.py \
            scripts/wasm_check_cdecoder.py
    } | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -d' ' -f1)
}

# Fetches every pinned library tarball into the cache once; each run checks its SHA-256 (fetch_pinned).
sources() {
    local row name version url sha file
    mkdir -p "$CACHE/src"
    for row in "${LIBRARIES[@]}"; do
        IFS='|' read -r name version url sha <<<"$row"
        file="$CACHE/src/$name-$version.tar.gz"
        fetch_pinned "$url" "$sha" "$file"
        echo "verified $name $version sha256=$sha $file"
    done
}

# One clean build into $1 (a new directory). Leaves the module at $1/$NAME, the link map and the checker's report
# beside it. The module's SHA-256 goes to $1/sha256.
build_once() {
    local work="$1" clang obj src link_log
    local -a cflags objs=()
    mkdir -p "$work/src" "$work/obj"
    sdk_unpack "$work/sdk"
    clang="$SDK_ROOT/bin/clang"
    cflags=(--target=wasm32-wasip1 --sysroot="$SDK_ROOT/share/wasi-sysroot"
        "${CFLAGS[@]}" "${WARNINGS[@]}" -ffile-prefix-map="$work=c-guest")
    for src in "${PROBE_SOURCES[@]}"; do
        cp "$SRC/$src" "$work/src/$src"
        obj="$work/obj/${src%.c}.o"
        "$clang" "${cflags[@]}" -c "$work/src/$src" -o "$obj"
        objs+=("$obj")
    done
    link_log="$work/link.log"
    if ! "$clang" --target=wasm32-wasip1 --sysroot="$SDK_ROOT/share/wasi-sysroot" \
        "${CFLAGS[@]}" "${LDFLAGS[@]}" -Wl,-Map="$work/link.map" \
        -o "$work/$NAME" "${objs[@]}" >"$link_log" 2>&1; then
        cat "$link_log" >&2
        die "link failed"
    fi
    uv run --no-project "$REPO/scripts/wasm_check.py" --role c-decoder "$work/$NAME" >"$work/check.txt" ||
        { cat "$work/check.txt" >&2; die "module shape check failed"; }
    sha256sum "$work/$NAME" | cut -d' ' -f1 >"$work/sha256"
}

build() {
    local first second
    command -v uv >/dev/null || die "uv not found"
    # -ffile-prefix-map takes `old=new`: a work directory with '=' in its path would be split at the wrong place.
    case "$CACHE" in
    *=*) die "the cache path contains '=', which -ffile-prefix-map cannot take" ;;
    esac
    mkdir -p "$CACHE" "$OUT"
    trap on_exit EXIT
    sdk_fetch
    uv run --no-project "$REPO/scripts/wasm_check.py" --self-test >"$CACHE/self-test.txt" 2>&1 ||
        { cat "$CACHE/self-test.txt" >&2; die "the shape checker's self-test failed"; }
    WORK="$(mktemp -d "$CACHE/build.XXXXXX")"
    build_once "$WORK/a"
    build_once "$WORK/b"
    first="$(cat "$WORK/a/sha256")"
    second="$(cat "$WORK/b/sha256")"
    [ "$first" = "$second" ] || die "two clean builds differ: $first vs $second"
    cp "$WORK/a/$NAME" "$OUT/$NAME"
    cp "$WORK/a/check.txt" "$OUT/check.txt"
    {
        echo "module=$NAME"
        echo "sha256=$first"
        echo "reproducible=two clean builds, each with a freshly unpacked SDK, identical"
        echo "checker=ok (scripts/wasm_check.py --role c-decoder), self_test=ok"
        grep '^imports=\|^import_names=\|^exports=' "$WORK/a/check.txt"
        echo "memory=declared by the link line (--max-memory); the c-decoder role does not check it"
        echo "sources=${PROBE_SOURCES[*]}"
        echo "flags=${CFLAGS[*]} ${LDFLAGS[*]}"
        echo "target=wasm32-wasip1 exec_model=reactor"
        echo "wasi_sdk=$SDK_NAME sha256=$SDK_SHA256 clang=$SDK_CLANG_ID"
    } >"$OUT/manifest.txt"
    echo "$first  $OUT/$NAME"
}

main() {
    case "${1:-build}" in
    --inputs-sha256) inputs_sha256 ;;
    sources) sources ;;
    build) build ;;
    *)
        echo "usage: c-guest.sh [build|sources|--inputs-sha256]" >&2
        exit 2
        ;;
    esac
}

main "$@"
