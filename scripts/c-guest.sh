#!/usr/bin/env bash
# The committed recipe for C-backed guests (ADR-0001 decision 9; docs/design/c-guest-build.md; #124; #28).
#
#   make c-guest                              two clean builds: the probe and every archive, compared, then checked
#   bash scripts/c-guest.sh                   the same (what `make c-guest` runs)
#   bash scripts/c-guest.sh sources           fetch and verify every pinned library tarball (not in make check)
#   bash scripts/c-guest.sh --inputs-sha256   the SHA-256 of every input of the build (the Makefile stamp)
#
# Output: dist/c-guest/probe.wasm (the probe), dist/c-guest/libopencdr_jpeg.a (the JPEG decoder's static archive) and
# dist/c-guest/manifest.txt. The probe (scripts/c-guest/probe.c and stubs.c) is a decoder-role module of the recipe's
# layout: it imports opencdr.read and opencdr.write and nothing else. Its shape check and the host's load check are its
# tests.
#
# Pipeline: the pinned wasi-sdk (scripts/wasi-sdk.sh) is fetched once into the cache and checked by SHA-256. Each build
# unpacks the SDK and each library tarball afresh into a new work directory, compiles the committed sources and headers
# for wasm32-wasip1, and archives the objects deterministically. Each archive's undefined symbols must be on its
# allow-list (the table below), so a libc call the shim does not own fails the build. Two builds run; their hashes must
# match before anything is copied to dist/c-guest. The network is used only for the SDK and the library tarballs, and
# each of them is fetched only when it is missing from the cache.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$REPO/dist/c-guest"
SRC="$REPO/scripts/c-guest"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/c-guest"
# The output names are constants: the survey found that renaming a module changes its bytes (research note, "Reproducibility").
NAME=probe.wasm
PROBE_SOURCES=(probe.c stubs.c)
# The build directory of the current run, removed on exit whatever the outcome.
WORK=""
# Set by library_file: the verified tarball of the last library named, and the name of its top directory.
LIB_FILE=""
LIB_TOP=""

export SOURCE_DATE_EPOCH=0

die() {
    echo "c-guest: $*" >&2
    exit 1
}

# shellcheck source=wasi-sdk.sh
. "$REPO/scripts/wasi-sdk.sh"

# The one table of the libraries: name | version | URL | SHA-256 of the tarball (docs/research/2026-12-05-c-codecs-wasm.md).
LIBRARIES=(
    "libjpeg-turbo|3.2.1|https://github.com/libjpeg-turbo/libjpeg-turbo/archive/refs/tags/3.2.1.tar.gz|6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13"
    "libwebp|1.6.0|https://github.com/webmproject/libwebp/archive/refs/tags/v1.6.0.tar.gz|93a852c2b3efafee3723efd4636de855b46f9fe1efddd607e1f42f60fc8f2136"
)

# The one table of the static archives the decoders link. Columns, separated by |:
#   archive | library (a LIBRARIES name) | scripts/c-guest/<dir> (sources.txt, the generated headers jconfig.h, jconfigint.h
#   and jversion.h, and shim.c) | -D defines of this library | warning relaxations of this library | the undefined symbols
#   the archive may import. __indirect_function_table and __stack_pointer are not imports: wasm objects name them and the
#   link defines them (the module's own table and shadow stack). Every other name must be one this library's glue provides.
# A library is one row here; a guest links the archive by its own row. The defines and the relaxations are the only
# per-library compile flags: every other flag is in CFLAGS and WARNINGS below. The relaxation for libjpeg is upstream's
# own: its no-op memory manager (jmemnobs.c) and the callback signatures of the memory and message managers take
# arguments they do not use, and -Wextra flags those. It applies to the upstream sources only: shim.c keeps -Werror in full.
ARCHIVES=(
    "libopencdr_jpeg.a|libjpeg-turbo|jpeg|-DNO_GETENV|-Wno-unused-parameter|malloc calloc free opencdr_jpeg_read __indirect_function_table __stack_pointer"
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
    local row archive
    if [ -n "$WORK" ]; then
        rm -rf "$WORK"
    fi
    if [ "$status" -ne 0 ]; then
        rm -f "$OUT/$NAME" "$OUT/.inputs.sha256"
        for row in "${ARCHIVES[@]}"; do
            IFS='|' read -r archive _ <<<"$row"
            rm -f "$OUT/$archive"
        done
    fi
}

# The SHA-256 of the build's inputs (one line). The Makefile's stamp is rewritten from it, so a content change, never
# a timestamp, decides whether the modules are rebuilt.
inputs_sha256() {
    (cd "$REPO" && {
        find scripts/c-guest -type f
        printf '%s\n' scripts/c-guest.sh scripts/wasi-sdk.sh scripts/pinned-fetch.sh scripts/wasm_check.py \
            scripts/wasm_check_cdecoder.py
    } | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -d' ' -f1)
}

# Sets LIB_FILE and LIB_TOP for the library named $1, fetching its tarball into the cache only when it is missing. The
# SHA-256 is checked on every call (fetch_pinned), so a cache hit is verified too.
library_file() {
    local row name version url sha
    for row in "${LIBRARIES[@]}"; do
        IFS='|' read -r name version url sha <<<"$row"
        if [ "$name" = "$1" ]; then
            LIB_FILE="$CACHE/src/$name-$version.tar.gz"
            LIB_TOP="$name-$version"
            fetch_pinned "$url" "$sha" "$LIB_FILE"
            return 0
        fi
    done
    die "no pinned library named $1"
}

# Fetches every pinned library tarball into the cache once; each run checks its SHA-256 (fetch_pinned).
sources() {
    local row name
    mkdir -p "$CACHE/src"
    for row in "${LIBRARIES[@]}"; do
        IFS='|' read -r name _ <<<"$row"
        library_file "$name"
        echo "verified $LIB_TOP sha256 $(sha256sum "$LIB_FILE" | cut -d' ' -f1) $LIB_FILE"
    done
}

# Builds the archive of ARCHIVES row $1 inside the build directory $2 (build_once): a fresh unpacking of the library's
# tarball, the committed headers and sources, one object per source file, a deterministic archive, and the undefined-
# symbol check. Leaves $2/<archive>, $2/<archive>.sha256 and $2/<archive>.undefined there.
build_archive() {
    local row="$1" work="$2" archive library dir defines relaxed allowed tree lib clang src obj sym
    local -a cflags defs relax upstream objs=()
    IFS='|' read -r archive library dir defines relaxed allowed <<<"$row"
    library_file "$library"
    tree="$work/$archive.d"
    lib="$tree/$LIB_TOP"
    mkdir -p "$tree/inc" "$tree/obj"
    tar -xzf "$LIB_FILE" -C "$tree" --no-same-owner || die "could not unpack $LIB_FILE"
    [ -d "$lib/src" ] || die "the unpacked $library has no src/ directory"
    cp "$SRC/$dir/jconfig.h" "$SRC/$dir/jconfigint.h" "$SRC/$dir/jversion.h" "$tree/inc/"
    cp "$SRC/$dir/shim.c" "$tree/shim.c"
    clang="$SDK_ROOT/bin/clang"
    cflags=(--target=wasm32-wasip1 --sysroot="$SDK_ROOT/share/wasi-sysroot"
        "${CFLAGS[@]}" "${WARNINGS[@]}" -ffile-prefix-map="$work=c-guest"
        -I"$tree/inc" -I"$lib/src")
    read -r -a defs <<<"$defines"
    read -r -a relax <<<"$relaxed"
    cflags+=(${defs[@]+"${defs[@]}"})
    # The warning relaxations are upstream's alone: the upstream sources compile with them, shim.c with the full WARNINGS.
    upstream=("${cflags[@]}" ${relax[@]+"${relax[@]}"})
    while IFS= read -r src; do
        case "$src" in
        '' | '#'*) continue ;;
        esac
        obj="$tree/obj/${src//\//_}.o"
        "$clang" "${upstream[@]}" -c "$lib/$src" -o "$obj" || die "$archive: $src did not compile"
        objs+=("$obj")
    done <"$SRC/$dir/sources.txt"
    obj="$tree/obj/shim.c.o"
    "$clang" "${cflags[@]}" -c "$tree/shim.c" -o "$obj" || die "$archive: shim.c did not compile"
    objs+=("$obj")
    "$SDK_ROOT/bin/llvm-ar" rcsD "$work/$archive" "${objs[@]}"
    # Undefined symbols: an U (or weak) entry that no member of the archive defines.
    "$SDK_ROOT/bin/llvm-nm" --format=posix "$work/$archive" |
        awk 'NF >= 2 && $2 ~ /^[A-Za-z]$/ { if ($2 == "U" || $2 == "w") { und[$1] = 1 } else { def[$1] = 1 } }
             END { for (s in und) if (!(s in def)) print s }' |
        LC_ALL=C sort >"$work/$archive.undefined"
    # A floor: the symbols every decoder archive imports (the allocator libjpeg calls, and the read callback the shim pulls
    # its input through). An empty or truncated list would otherwise pass the allow-list check vacuously.
    for sym in malloc opencdr_jpeg_read; do
        grep -qx "$sym" "$work/$archive.undefined" ||
            die "$archive: its undefined symbols lack $sym; llvm-nm's output changed, or the archive is not what was built"
    done
    while IFS= read -r sym; do
        [ -n "$sym" ] || continue
        case " $allowed " in
        *" $sym "*) ;;
        *) die "$archive imports $sym, which is not on its allow-list (scripts/c-guest.sh ARCHIVES)" ;;
        esac
    done <"$work/$archive.undefined"
    sha256sum "$work/$archive" | cut -d' ' -f1 >"$work/$archive.sha256"
}

# One clean build into $1 (a new directory). Leaves the probe at $1/$NAME, its link map and the checker's report beside
# it, the probe's SHA-256 in $1/sha256, and every archive of ARCHIVES in $1.
build_once() {
    local work="$1" clang obj src link_log row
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
    for row in "${ARCHIVES[@]}"; do
        build_archive "$row" "$work"
    done
}

# The undefined symbols of an archive as one comma-separated line, for the manifest.
undefined_line() {
    tr '\n' ',' <"$1" | sed 's/,$//'
}

build() {
    local first second row archive library defines a_sha b_sha
    command -v uv >/dev/null || die "uv not found"
    # -ffile-prefix-map takes `old=new`: a work directory with '=' in its path would be split at the wrong place.
    case "$CACHE" in
    *=*) die "the cache path contains '=', which -ffile-prefix-map cannot take" ;;
    esac
    mkdir -p "$CACHE" "$OUT"
    trap on_exit EXIT
    sdk_fetch
    for row in "${ARCHIVES[@]}"; do
        IFS='|' read -r _ library _ <<<"$row"
        library_file "$library"
    done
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
        echo "reproducible=two clean builds, each with a freshly unpacked SDK and library, identical"
        echo "checker=ok (scripts/wasm_check.py --role c-decoder), self_test=ok"
        grep '^imports=\|^import_names=\|^exports=' "$WORK/a/check.txt"
        echo "memory=declared by the link line (--max-memory); the c-decoder role does not check it"
        echo "sources=${PROBE_SOURCES[*]}"
        echo "flags=${CFLAGS[*]} ${LDFLAGS[*]}"
        echo "target=wasm32-wasip1 exec_model=reactor"
        echo "wasi_sdk=$SDK_NAME sha256=$SDK_SHA256 clang=$SDK_CLANG_ID"
    } >"$OUT/manifest.txt"
    echo "$first  $OUT/$NAME"
    for row in "${ARCHIVES[@]}"; do
        IFS='|' read -r archive library _ defines _ _ <<<"$row"
        a_sha="$(cat "$WORK/a/$archive.sha256")"
        b_sha="$(cat "$WORK/b/$archive.sha256")"
        [ "$a_sha" = "$b_sha" ] || die "two clean builds of $archive differ: $a_sha vs $b_sha"
        cp "$WORK/a/$archive" "$OUT/$archive"
        {
            echo "archive=$archive"
            echo "library=$library"
            echo "sha256=$a_sha"
            echo "reproducible=two clean builds of the archive, identical"
            echo "undefined_symbols=$(undefined_line "$WORK/a/$archive.undefined")"
            echo "defines=$defines"
        } >>"$OUT/manifest.txt"
        echo "$a_sha  $OUT/$archive"
    done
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
