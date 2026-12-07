#!/usr/bin/env bash
# Build the guest test modules into dist/guests (make wasm; make guests; make rs-test runs it when the inputs changed).
#
#   scripts/wasm.sh                    build every guest module, then check dist/guests/identify.wasm
#   scripts/wasm.sh <guest>...         build the named guest modules (png-encoder png-decoder tiff-encoder jpeg-encoder jpeg-decoder identify hostile)
#   scripts/wasm.sh --inputs-sha256    print the SHA-256 of every input of the build (the Makefile stamp)
#
# This script is the one home of every guest build flag. The table below holds, per module: its cargo package, its cargo
# features (empty: the default set), its RUSTFLAGS, the static archive of the C recipe it links (empty: none) and the
# shape role its checker applies (empty: none). The output is dist/guests/<guest>.wasm. Each module is built for wasm32 in
# its own target directory (target/wasm-guests/<guest>), so the roles keep separate caches, and is copied to dist/guests
# through a .partial file. The tests read those files and never build: a nested cargo run inside a test waits on the outer
# run's target-directory lock forever.
#
# identify is the module wall_2 asserts: `mvp` codegen, a 16 KiB shadow stack and one memory fixed at 256 KiB (minimum
# and maximum both 256 KiB). Its shape rules are the checker's (scripts/wasm_check.py --role identify).
#
# A module that links an archive (dist/c-guest, built by `make c-guest`) is cleaned in its package before every build:
# cargo does not track the archive, so a changed archive would otherwise leave a stale module. The archives' SHA-256 is part
# of --inputs-sha256, so the Makefile's stamp moves with them too.
#
# The inputs of --inputs-sha256 are every Rust source and manifest under crates/ and tests/guests/ except the host
# (which no guest links), plus Cargo.toml, Cargo.lock, this script and the archives that rows name, so a change to a guest's
# code, to any flag or to a linked archive moves the stamp. Hashing is by content, never by mtime.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$REPO"

WASM_TARGET=wasm32-unknown-unknown
OUT=dist/guests
# Where the C recipe writes its archives (scripts/c-guest.sh, ARCHIVES).
C_OUT=dist/c-guest

die() {
    echo "wasm: $*" >&2
    exit 1
}

# guest | cargo package | cargo features | RUSTFLAGS | archive | shape role. The one table: the only place a guest build flag is
# written. An archive is a file name under dist/c-guest; a role is a scripts/wasm_check.py --role.
GUESTS=(
    # The PNG and APNG encoder: the encoder role, a 256 KiB shadow stack and a 16 MiB declared memory maximum.
    "png-encoder|opencdr-guest-png|encoder|-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=16777216||"
    # The PNG decoder: the decoder role, the same shadow stack and a 1 GiB declared maximum (the host caps each run).
    "png-decoder|opencdr-guest-png|decoder|-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824||"
    # The TIFF encoder (opencdr-guest-tiff): a 256 KiB shadow stack and the decoders' 1 GiB declared memory maximum. A
    # page's held compressed strips grow with its pixels (ADR-0003 decision 3), so a 16 MiB maximum would refuse a page
    # the policy's max_memory admits, as an internal error; the host's limiter caps each run at max_memory instead.
    "tiff-encoder|opencdr-guest-tiff||-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824||"
    # The baseline JPEG encoder (opencdr-guest-jpeg over jpeg-encoder 0.7.1, ADR-0002 decision 7): the encoder role, a 256 KiB
    # shadow stack and a 16 MiB declared memory maximum. Its memory is the MCU row (about 48 bytes a column, ADR-0003), so the
    # maximum fits a 65,535-wide page; the host's limiter caps each run at max_memory.
    "jpeg-encoder|opencdr-guest-jpeg|encoder|-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=16777216||encoder"
    # The JPEG decoder (opencdr-guest-jpeg over libjpeg-turbo 3.2.1, ADR-0001 decision 9): the decoder role, a 256 KiB shadow
    # stack and the decoders' 1 GiB declared memory maximum (the host caps each run). Its archive is libjpeg-turbo's, which
    # `make c-guest` builds; the build links it by absolute path.
    "jpeg-decoder|opencdr-guest-jpeg|decoder|-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824|libopencdr_jpeg.a|c-decoder"
    # identify: mvp codegen, a 16 KiB shadow stack, one memory fixed at 256 KiB.
    "identify|opencdr-guest-identify||-C target-cpu=mvp -C link-arg=-zstack-size=16384 -C link-arg=--initial-memory=262144 -C link-arg=--max-memory=262144||"
    # The hostile test decoder: the decoder link flags, no features.
    "hostile|opencdr-hostile||-C link-arg=-zstack-size=262144 -C link-arg=--max-memory=1073741824||"
)

NAMES=()
for row in "${GUESTS[@]}"; do
    NAMES+=("${row%%|*}")
done

if [ "${1:-}" = "--inputs-sha256" ]; then
    {
        {
            find crates tests/guests -path crates/opencdr-host -prune -o -type f \( -name '*.rs' -o -name Cargo.toml \) -print
            echo Cargo.toml
            echo Cargo.lock
            echo scripts/wasm.sh
        } | LC_ALL=C sort | xargs -d '\n' sha256sum
        for row in "${GUESTS[@]}"; do
            IFS='|' read -r _ _ _ _ archive _ <<<"$row"
            if [ -n "$archive" ]; then
                if [ -s "$REPO/$C_OUT/$archive" ]; then
                    sha256sum "$REPO/$C_OUT/$archive"
                else
                    echo "absent $C_OUT/$archive"
                fi
            fi
        done
    } | sha256sum | cut -d' ' -f1
    exit 0
fi

is_guest() {
    local candidate
    for candidate in "${NAMES[@]}"; do
        if [ "$candidate" = "$1" ]; then
            return 0
        fi
    done
    return 1
}

# The table row of guest $1.
row_of() {
    local row
    for row in "${GUESTS[@]}"; do
        if [ "${row%%|*}" = "$1" ]; then
            printf '%s\n' "$row"
            return 0
        fi
    done
    return 1
}

# Builds guest $1 into dist/guests/<guest>.wasm. The inherited CARGO_ENCODED_RUSTFLAGS is removed: it outranks RUSTFLAGS
# without any error, so the module would silently lose its flags.
build_guest() {
    local guest="$1" row pkg features flags archive cargo target built dest
    local -a args
    row="$(row_of "$guest")"
    IFS='|' read -r _ pkg features flags archive _ <<<"$row"
    cargo="${CARGO:-cargo}"
    target="$REPO/target/wasm-guests/$guest"
    args=(build --release --locked --target "$WASM_TARGET" -p "$pkg")
    if [ -n "$features" ]; then
        args+=(--no-default-features --features "$features")
    fi
    args+=(--target-dir "$target")
    if [ -n "$archive" ]; then
        flags="$flags -C link-arg=$REPO/$C_OUT/$archive"
        # Cargo does not track the archive: clean the package, so the module is compiled and linked again.
        "$cargo" clean -p "$pkg" --release --target "$WASM_TARGET" --target-dir "$target" -q ||
            die "could not clean $pkg before linking $archive"
    fi
    echo "wasm: building $guest ($pkg)" >&2
    if ! env -u CARGO_ENCODED_RUSTFLAGS RUSTFLAGS="$flags" "$cargo" "${args[@]}"; then
        die "the module $guest did not build (cargo's output is above); set up the target with 'rustup target add $WASM_TARGET'"
    fi
    built="$target/$WASM_TARGET/release/${pkg//-/_}.wasm"
    [ -s "$built" ] || die "cargo produced no $built"
    dest="$OUT/$guest.wasm"
    cp "$built" "$dest.partial"
    mv "$dest.partial" "$dest"
}

# The shape check of module $2 under role $1 (scripts/wasm_check.py): the rules must hold and the checker must print the
# verdict. The checker's report is printed, so its import line is in the build's log.
check_module() {
    local role="$1" file="$2" report status=0
    report="$(uv run --no-project scripts/wasm_check.py --role "$role" "$file")" || status=$?
    printf '%s\n' "$report"
    [ "$status" -eq 0 ] || die "$file failed the $role shape check (exit $status)"
    if ! grep -qx 'verdict=ok' <<<"$report"; then
        die "$file: the checker printed no verdict=ok line"
    fi
}

# The guests to build: every one with no argument, else the named ones (each must be in the table).
WANTED=()
if [ "$#" -eq 0 ]; then
    WANTED=("${NAMES[@]}")
else
    for name in "$@"; do
        is_guest "$name" || die "unknown guest '$name'; the guests are: ${NAMES[*]}"
        WANTED+=("$name")
    done
fi

command -v uv >/dev/null || die "uv not found: install uv to run the shape checks"
mkdir -p "$OUT"
for guest in "${WANTED[@]}"; do
    IFS='|' read -r _ _ _ _ archive role <<<"$(row_of "$guest")"
    if [ -n "$archive" ] && [ ! -s "$REPO/$C_OUT/$archive" ]; then
        die "$C_OUT/$archive is missing: build the C archives with 'make c-guest' (scripts/c-guest.sh) first"
    fi
    build_guest "$guest"
    if [ -n "$role" ]; then
        check_module "$role" "$OUT/$guest.wasm"
    fi
done
check_module identify "$OUT/identify.wasm"
echo "wasm: built the guest modules into $OUT; identify.wasm passed the shape check"
