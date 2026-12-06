#!/usr/bin/env bash
# Build the verifier's wasm module (ADR-0004 decisions 6 and 7; ADR-0001 decision 6; #166).
#
#   make verifier
#
# Two clean builds, each followed by the smoke test (scripts/verifier-smoke.py) and the shape check
# (scripts/wasm_check.py); the hashes must match. Output in dist/verifier/ (gitignored, never
# committed): `verifier.wasm` only when the Lean wrapper says `-- tables: generated`, otherwise
# `verifier.placeholder.wasm`, plus a manifest.
#
# Pipeline: fetch wasi-sdk 34 once into a cache outside the repo and check its SHA-256; unpack it
# afresh for each build; compile the Lean verifier to C in a fresh work directory (`lake build
# OpenCDRWasm`); compile the verifier's import closure and runtime/ with clang for wasm32 with no
# WASI libc; link with no imports; check the link map lists only our objects. The network is used
# only for that one SDK fetch.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROOFS="$REPO/proofs"
OUT="$REPO/dist/verifier"

# Pins. The SDK digest is the GitHub release asset digest of wasi-sdk-34 (x86_64 Linux tarball),
# also recorded in docs/research/2026-12-05-c-codecs-wasm.md. Changing a pin is a review item.
SDK_NAME="wasi-sdk-34.0-x86_64-linux"
SDK_URL="https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/${SDK_NAME}.tar.gz"
SDK_SHA256="b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4"
SDK_CLANG_ID="23.1.0-wasi-sdk"

# The cache lives outside the repository (never under /tmp: tmpfs is RAM).
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/verifier"

# Lean comes from elan; `lean-toolchain` pins the version.
if [ -d "$HOME/.elan/bin" ]; then
    PATH="$HOME/.elan/bin:$PATH"
    export PATH
fi
export SOURCE_DATE_EPOCH=0

ARCHIVE=""
SDK_ROOT=""
TABLES=""
NAME=""

die() {
    echo "verifier-build: $*" >&2
    exit 1
}

fetch_archive() {
    ARCHIVE="$CACHE/dl/$SDK_NAME.tar.gz"
    if [ ! -f "$ARCHIVE" ]; then
        mkdir -p "$CACHE/dl"
        local partial
        partial="$(mktemp -d "$CACHE/dl/fetch.XXXXXX")"
        curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
            -o "$partial/archive.tar.gz" "$SDK_URL" || die "could not fetch $SDK_URL"
        mv "$partial/archive.tar.gz" "$ARCHIVE"
        rmdir "$partial"
    fi
    echo "$SDK_SHA256  $ARCHIVE" | sha256sum -c --status - ||
        die "wasi-sdk archive $ARCHIVE does not match the pinned SHA-256 (delete it and retry)"
}

# Unpack the verified archive into a fresh directory: a build never reuses an earlier unpacking.
unpack_sdk() {
    local dest="$1"
    mkdir -p "$dest"
    tar -xzf "$ARCHIVE" -C "$dest" --no-same-owner || die "could not unpack $ARCHIVE"
    SDK_ROOT="$dest/$SDK_NAME"
    [ -x "$SDK_ROOT/bin/clang" ] || die "the unpacked SDK has no clang"
    local version
    version="$("$SDK_ROOT/bin/clang" --version)"
    case "$version" in
    *"$SDK_CLANG_ID"*) ;;
    *) die "$SDK_ROOT/bin/clang is not $SDK_CLANG_ID" ;;
    esac
}

# The table source is declared by the Lean wrapper: `-- tables: placeholder|generated`.
read_tables_kind() {
    local line
    line="$(grep -m1 '^-- tables: ' "$PROOFS/runtime/OpenCDRWasm.lean" || true)"
    case "$line" in
    "-- tables: placeholder") TABLES=placeholder ;;
    "-- tables: generated") TABLES=generated ;;
    *) die "proofs/runtime/OpenCDRWasm.lean must declare '-- tables: placeholder' or '-- tables: generated'" ;;
    esac
    if [ "$TABLES" = generated ]; then
        NAME=verifier.wasm
    else
        NAME=verifier.placeholder.wasm
    fi
}

# Modules of the verifier's import closure, from the `// Imports:` header of each emitted C file,
# breadth first from OpenCDRWasm. Prints one module per line; an empty closure is an error.
closure_of() {
    local ir="$1"
    local -a queue=(OpenCDRWasm)
    local -a order=()
    local module file next i=0
    while [ "$i" -lt "${#queue[@]}" ]; do
        module="${queue[$i]}"
        i=$((i + 1))
        case " ${order[*]} " in *" $module "*) continue ;; esac
        order+=("$module")
        file="$ir/$(echo "$module" | tr . /).c"
        [ -f "$file" ] || die "no emitted C for $module"
        while IFS= read -r next; do
            case " ${order[*]} " in *" $next "*) ;; *) queue+=("$next") ;; esac
        done < <(grep -m1 '^// Imports:' "$file" | grep -o 'OpenCDR\.[A-Za-z0-9_.]*' | sort -u || true)
    done
    [ "${#order[@]}" -gt 0 ] || die "the verifier's import closure is empty"
    printf '%s\n' "${order[@]}"
}

# One clean build into $1 (a new directory). Writes $1/sha256 and leaves the module at $1/$NAME.
build_once() {
    local work="$1"
    local sdk_dir="$work/sdk"
    mkdir -p "$work"
    unpack_sdk "$sdk_dir"
    # A copy of the sources only, without any `.lake`: no Lean output of an earlier run (a restored
    # cache, an incremental build) can reach this build, so the same inputs always give the same module.
    (cd "$PROOFS" && tar --exclude=.lake -cf - .) | (cd "$work" && tar -xf -)
    (cd "$work" && lake build OpenCDRWasm >"$work/lake.log" 2>&1) ||
        die "lake build OpenCDRWasm failed: see $work/lake.log"
    local lean_inc
    lean_inc="$(cd "$work" && lean --print-prefix)/include"
    local ir="$work/.lake/build/ir"
    local clang="$SDK_ROOT/bin/clang"
    local common=(--target=wasm32-unknown-unknown --sysroot="$SDK_ROOT/share/wasi-sysroot"
        -O2 -DNDEBUG -ffunction-sections -fdata-sections -fno-builtin
        -ffile-prefix-map="$work=verifier" -I"$lean_inc")
    local -a modules=()
    local line
    while IFS= read -r line; do
        modules+=("$line")
    done < <(closure_of "$ir")
    [ "${#modules[@]}" -gt 0 ] || die "no closure modules"
    local -a objs=()
    local module obj
    mkdir -p "$work/obj"
    # Our C: the runtime and the glue, warnings are errors.
    "$clang" "${common[@]}" -Wall -Wextra -Werror -c "$PROOFS/runtime/runtime.c" -o "$work/obj/runtime.o"
    "$clang" "${common[@]}" -Wall -Wextra -Werror -c "$PROOFS/runtime/glue.c" -o "$work/obj/glue.o"
    objs+=("$work/obj/runtime.o" "$work/obj/glue.o")
    # The verifier's closure: emitted by Lean, warnings silenced (the emitter's unused constants).
    for module in "${modules[@]}"; do
        obj="$work/obj/$(echo "$module" | tr . _).o"
        "$clang" "${common[@]}" -w -c "$ir/$(echo "$module" | tr . /).c" -o "$obj"
        objs+=("$obj")
    done
    local link_log="$work/link.log"
    if ! "$clang" --target=wasm32-unknown-unknown -nostdlib -O2 \
        -Wl,--no-entry -Wl,--gc-sections -Wl,--strip-all \
        -Wl,--initial-memory=1048576 -Wl,--max-memory=1048576 -Wl,-z,stack-size=65536 \
        -Wl,--export=opencdr_window -Wl,--export=opencdr_verify_step \
        -Wl,--export=opencdr_verify_end -Wl,-Map="$work/link.map" \
        -o "$work/$NAME" "${objs[@]}" >"$link_log" 2>&1; then
        local undefined
        undefined="$(grep -o 'undefined symbol: [^ ]*' "$link_log" | sed 's/undefined symbol: //' | sort -u | tr '\n' ' ' || true)"
        if [ -n "$undefined" ]; then
            echo "verifier-build: the verifier references declarations that are neither its own nor in" >&2
            echo "verifier-build: runtime/: $undefined" >&2
            echo "verifier-build: Init functions are compiled Lean library code; the link map must not contain them" >&2
            echo "verifier-build: (ADR-0004 decision 6). Fix the verifier source (proofs/OpenCDR/IR/Verifier/*.lean)." >&2
        else
            cat "$link_log" >&2
        fi
        die "link failed"
    fi
    # The link map must list exactly our objects: no archive member, no Init, libleanrt, gmp or libc.
    if grep -q '\.a(' "$work/link.map"; then
        die "the link map lists an archive member (a library was linked)"
    fi
    # A map object line is `<path>/<name>.o:(<section>)`. Anchor it on the `/` before and the `:(`
    # after: an unanchored `[^/ ()]+\.o` also matches a directory whose random mktemp suffix starts
    # with `o` (`build.oXXXXXX`), which made CI see a phantom object `build.o`.
    local listed want unexpected missing obj
    listed="$(grep -oE '/[^/ ()]+\.o:\(' "$work/link.map" | sed -e 's|^/||' -e 's|:($||' | sort -u || true)"
    want="$(for obj in "${objs[@]}"; do basename "$obj"; done | sort -u)"
    if [ "$listed" != "$want" ]; then
        unexpected="$(comm -13 <(printf '%s\n' "$want") <(printf '%s\n' "$listed") | sed '/^$/d')"
        missing="$(comm -23 <(printf '%s\n' "$want") <(printf '%s\n' "$listed") | sed '/^$/d')"
        echo "verifier-build: the link map lists objects other than the runtime, the glue and the verifier's closure" >&2
        for obj in $unexpected; do
            echo "verifier-build: unexpected object: $obj; its map lines:" >&2
            grep -F -- "/$obj:(" "$work/link.map" | head -n 3 >&2 || echo "  (no map line names it)" >&2
        done
        for obj in $missing; do
            echo "verifier-build: expected object not linked: $obj" >&2
        done
        die "link map check failed (see the lines above)"
    fi
    uv run --no-project "$REPO/scripts/wasm_check.py" "$work/$NAME" >"$work/check.txt" ||
        { cat "$work/check.txt" >&2; die "module shape check failed"; }
    uv run --no-project "$REPO/scripts/verifier-smoke.py" "$work/$NAME" >"$work/smoke.txt" 2>&1 ||
        { cat "$work/smoke.txt" >&2; die "smoke test failed"; }
    sha256sum "$work/$NAME" | cut -d' ' -f1 >"$work/sha256"
    printf '%s\n' "${modules[@]}" >"$work/closure.txt"
}

# elan (the Lean toolchain manager) is installed only when `lake` is on neither PATH nor ~/.elan/bin, which is
# a fresh CI runner. The release archive is pinned by SHA-256 like the wasi-sdk, and installed without touching
# shell profiles; elan then fetches the toolchain named by proofs/lean-toolchain on first use. A machine with
# elan already is never changed. Other platforms keep the install-elan-yourself message.
ELAN_VERSION="v4.5.0"
ELAN_ARCHIVE="elan-x86_64-unknown-linux-gnu.tar.gz"
ELAN_SHA256="797beeb1244d07a6887942f85b32b5c03339c5a69adbb24ffa6ca747eb6bd5e4"

ensure_lean() {
    command -v lake >/dev/null && return 0
    [ "$(uname -s)-$(uname -m)" = "Linux-x86_64" ] || return 0
    local archive="$CACHE/elan/$ELAN_ARCHIVE" partial unpack
    echo "verifier-build: lake not found; installing elan $ELAN_VERSION into \$HOME/.elan" >&2
    if [ ! -f "$archive" ]; then
        mkdir -p "$CACHE/elan"
        partial="$(mktemp -d "$CACHE/elan/fetch.XXXXXX")"
        curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
            -o "$partial/archive.tar.gz" \
            "https://github.com/leanprover/elan/releases/download/$ELAN_VERSION/$ELAN_ARCHIVE" ||
            die "could not fetch elan $ELAN_VERSION"
        mv "$partial/archive.tar.gz" "$archive"
        rmdir "$partial"
    fi
    echo "$ELAN_SHA256  $archive" | sha256sum -c --status - ||
        die "elan archive $archive does not match the pinned SHA-256 (delete it and retry)"
    unpack="$(mktemp -d "$CACHE/elan/unpack.XXXXXX")"
    tar -xzf "$archive" -C "$unpack" --no-same-owner || die "could not unpack $archive"
    "$unpack/elan-init" -y --no-modify-path --default-toolchain none || die "elan-init failed"
    rm -rf "$unpack"
    PATH="$HOME/.elan/bin:$PATH"
    export PATH
}

# A failed build leaves no module and no stamp in dist/verifier: the next make rebuilds both, and a
# cache saved from this run can never hold a module next to a stamp it was not built from.
on_exit() {
    local status=$?
    if [ "$status" -ne 0 ]; then
        rm -f "$OUT"/verifier*.wasm "$OUT/.inputs.sha256"
    fi
}

# The SHA-256 of the verifier's inputs (one line). The Makefile's stamp is rewritten from it, so a
# content change, never a timestamp, decides whether the module is rebuilt.
inputs_sha256() {
    (cd "$REPO" && {
        find proofs -type f -not -path '*/.lake/*' -not -name '*.md'
        printf '%s\n' scripts/verifier-build.sh scripts/wasm_check.py scripts/verifier-smoke.py
    } | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -d' ' -f1)
}

main() {
    if [ "${1:-}" = "--inputs-sha256" ]; then
        inputs_sha256
        return 0
    fi
    mkdir -p "$CACHE"
    trap on_exit EXIT
    ensure_lean
    command -v lake >/dev/null || die "lake not found: install elan (https://github.com/leanprover/elan)"
    command -v uv >/dev/null || die "uv not found"
    read_tables_kind
    if [ "$NAME" = verifier.wasm ] && [ "$TABLES" != generated ]; then
        die "refusing to create verifier.wasm: the tables are not generated"
    fi
    fetch_archive
    uv run --no-project "$REPO/scripts/wasm_check.py" --self-test >"$CACHE/self-test.txt" 2>&1 ||
        { cat "$CACHE/self-test.txt" >&2; die "the shape checker's self-test failed"; }
    local base
    base="$(mktemp -d "$CACHE/build.XXXXXX")"
    build_once "$base/a"
    build_once "$base/b"
    local first second
    first="$(cat "$base/a/sha256")"
    second="$(cat "$base/b/sha256")"
    [ "$first" = "$second" ] || die "two clean builds differ: $first vs $second"
    mkdir -p "$OUT"
    if [ "$TABLES" != generated ]; then
        rm -f "$OUT/verifier.wasm"
    fi
    cp "$base/a/$NAME" "$OUT/$NAME"
    cp "$base/a/link.map" "$OUT/link.map"
    cp "$base/a/check.txt" "$OUT/check.txt"
    cp "$base/a/smoke.txt" "$OUT/smoke.txt"
    {
        echo "module=$NAME"
        echo "sha256=$first"
        echo "tables=$TABLES"
        echo "reproducible=two clean builds, identical"
        echo "smoke=ok (scripts/verifier-smoke.py)"
        echo "checker=ok (scripts/wasm_check.py), self_test=ok"
        echo "wasi_sdk=$SDK_NAME sha256=$SDK_SHA256"
        echo "lean=$(cd "$PROOFS" && lean --version)"
        echo "closure=$(tr '\n' ' ' <"$base/a/closure.txt")"
    } >"$OUT/manifest.txt"
    if [ "$NAME" = verifier.wasm ] && ! grep -q '^tables=generated$' "$OUT/manifest.txt"; then
        die "refusing to keep verifier.wasm: the manifest does not say tables=generated"
    fi
    echo "$first  $OUT/$NAME"
    rm -rf "$base"
}

main "$@"
