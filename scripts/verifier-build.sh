#!/usr/bin/env bash
# Build the verifier's wasm module (ADR-0004 decisions 6 and 7; ADR-0001 decision 6; #166).
#
#   make verifier
#
# Two clean builds, each followed by the smoke test (scripts/verifier-smoke.py) and the shape check
# (scripts/wasm_check.py); the hashes must match. Output in dist/verifier/ (gitignored, never
# committed): `verifier.wasm`, built from the generated Tables.v1, plus a manifest.
#
# Pipeline: fetch wasi-sdk 34 once into a cache outside the repo and check its SHA-256; unpack it
# afresh for each build; compile the Lean verifier to C in a fresh work directory (`lake build
# OpenCDRWasm`); compile the verifier's import closure and runtime/ with clang for wasm32 with no
# WASI libc; link with no imports; check the link map lists only our objects. The network is used
# only for that one SDK fetch.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROOFS="$REPO/proofs"
# The toolchain is the one proofs/lean-toolchain names, whatever the environment or an elan directory override says:
# every lean and lake of this script resolves through it (#185).
export ELAN_TOOLCHAIN="$(tr -d '[:space:]' <"$PROOFS/lean-toolchain")"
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

# The Lean toolchain pin: manifest, digest, the build-time check (#185).
source "$REPO/scripts/lean-toolchain-pin.sh"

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

# The table source is declared by the Lean wrapper. Only the generated Tables.v1 is built: the module is
# always dist/verifier/verifier.wasm, and a wrapper that declares anything else is refused.
read_tables_kind() {
    local line
    line="$(grep -m1 '^-- tables: ' "$PROOFS/runtime/OpenCDRWasm.lean" || true)"
    case "$line" in
    "-- tables: generated") TABLES=generated ;;
    *) die "proofs/runtime/OpenCDRWasm.lean must declare '-- tables: generated' (the placeholder is retired)" ;;
    esac
    NAME=verifier.wasm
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

# The static-constructor gate (#178, ir-proofs.md section 6, F1). Lean writes a closed constructor term as a
# `static const lean_ctor_object`. On wasm32 a scalar field of such an object is wrong when it is written as a
# pointer-width literal (LEAN_SCALAR_PTR_LITERAL) or when the object's size does not cover its scalar tail: a
# UInt64 is truncated, a USize read straddles the next header. So the build refuses any static constructor in the
# closure that carries scalar bytes, and names it.
#
# The matcher is exercised first, on synthetic lines of every form the emitter writes and of the forms that must
# not match. If an expectation fails (the emitter's format changed, or the matcher is wrong), the scan does not run
# and the build fails, so a format change cannot make the gate pass silently.

# The matcher: exit 0 when one emitted line is a static constructor object with scalar bytes, that is when its
# `m_cs_sz` has a non-zero scalar tail after the pointer and size_t terms (`+ N,` with N > 0), or when it is written
# with LEAN_SCALAR_PTR_LITERAL. Only `static const lean_ctor_object` lines count: string and array objects are other
# types, with their own sizes.
scalar_static_line() {
    case "$1" in
    *"static const lean_ctor_object "*) ;;
    *) return 1 ;;
    esac
    if printf '%s\n' "$1" | grep -qE 'm_cs_sz = [^,]*\+ [1-9][0-9]*,'; then
        return 0
    fi
    case "$1" in
    *LEAN_SCALAR_PTR_LITERAL*) return 0 ;;
    esac
    return 1
}

# The control: one synthetic line per form, with what the matcher must say about it. Exit 0 only when every
# expectation holds; each failure is printed by name.
scalar_static_control() {
    local -a names=() expects=() lines=()
    local failures=0 index got
    add_case() {
        names+=("$1")
        expects+=("$2")
        lines+=("$3")
    }
    add_case "a plain scalar tail (sizeof(void*)*2 + 24)" 1 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 24, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)), ((lean_object*)(((size_t)(0) << 1) | 1)), (lean_object*)32, (lean_object*)0, (lean_object*)1, (lean_object*)0}};'
    add_case "a scalar tail with no object fields (sizeof(void*)*0 + 8)" 1 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 0}, .m_objs = {(lean_object*)7, (lean_object*)0}};'
    add_case "a USize field plus a scalar tail (sizeof(void*)*1 + sizeof(size_t)*1 + 8)" 1 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + sizeof(size_t)*1 + 8, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_d_value), (lean_object*)5, (lean_object*)0}};'
    add_case "a LEAN_SCALAR_PTR_LITERAL object (no tail counted)" 1 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 0}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(32, 0, 0, 0, 0, 0, 0, 0)}};'
    add_case "a pointer-only object (sizeof(void*)*2, must not match)" 0 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2, .m_other = 2, .m_tag = 0}, .m_objs = {(lean_object*)&lp_a_value, (lean_object*)&lp_b_value}};'
    add_case "a zero scalar tail (sizeof(void*)*2 + 0, must not match)" 0 \
        'static const lean_ctor_object lp_c_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 0}, .m_objs = {(lean_object*)&lp_a_value, (lean_object*)&lp_b_value}};'
    add_case "a string object with a size and a tail (must not match: another type)" 0 \
        'static const lean_string_object lp_s_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_string_object) + 16, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "abc"};'
    add_case "an array object with a size and a tail (must not match: another type)" 0 \
        'static const lean_array_object lp_r_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_array_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 246}, .m_size = 0, .m_capacity = 0, .m_data = {}};'
    add_case "a statement that is not a declaration (must not match)" 0 \
        '  lean_ctor_set_uint64(o, 8, v);'
    for index in "${!names[@]}"; do
        if scalar_static_line "${lines[index]}"; then
            got=1
        else
            got=0
        fi
        if [ "$got" != "${expects[index]}" ]; then
            echo "verifier-build: scan control failed: ${names[index]}: the matcher says $got, the control expects ${expects[index]}" >&2
            failures=$((failures + 1))
        fi
    done
    [ "$failures" -eq 0 ]
}

static_scalar_gate() {
    local ir="$1"
    shift
    scalar_static_control ||
        die "the static-constructor scan's control failed (see above): the emitter's format or the matcher changed; the scan does not run"
    local module file entry content symbol count=0
    for module in "$@"; do
        file="$ir/$(echo "$module" | tr . /).c"
        while IFS= read -r entry; do
            content="${entry#*:}"
            scalar_static_line "$content" || continue
            symbol="$(printf '%s\n' "$content" | sed -E 's/^static const lean_ctor_object ([^ ]+) = .*/\1/; s/_value$//')"
            count=$((count + 1))
            if [ "$count" -le 20 ]; then
                echo "verifier-build: static constructor with scalar bytes: $symbol ($file:${entry%%:*})" >&2
            fi
        done < <(grep -n 'static const lean_ctor_object' "$file" || true)
    done
    if [ "$count" -gt 0 ]; then
        echo "verifier-build: $count static constructor(s) with scalar bytes (the first 20 are listed above)." >&2
        echo "verifier-build: On wasm32 a scalar field of such an object is read at the wrong width (ir-proofs.md section 6, F1)." >&2
        echo "verifier-build: Fix: the module that emits it must set 'set_option compiler.extract_closed false' (every module" >&2
        echo "verifier-build: of the verifier's closure does), so Lean builds the constructor at initialisation." >&2
        die "the static constructor gate failed"
    fi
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
    check_toolchain_pin "$work"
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
    # The closure the compiler used (the `// Imports:` headers of the emitted C) must be the closure the input stamp
    # hashes (closure_modules, read from the sources). A module imported in a form the source parser does not read
    # would otherwise reach the module without changing the stamp, so the two must agree, or the build dies.
    local declared emitted extra
    declared="$(closure_modules | sort)" || die "cannot read the verifier's import closure from the sources"
    emitted="$(printf '%s\n' "${modules[@]}" | sort)"
    if [ "$declared" != "$emitted" ]; then
        extra="$(comm -23 <(printf '%s\n' "$emitted") <(printf '%s\n' "$declared") | sed '/^$/d')"
        for module in $extra; do
            echo "verifier-build: compiled but not in the input stamp's closure: $module" >&2
        done
        extra="$(comm -13 <(printf '%s\n' "$emitted") <(printf '%s\n' "$declared") | sed '/^$/d')"
        for module in $extra; do
            echo "verifier-build: in the input stamp's closure but not compiled: $module" >&2
        done
        die "the compiled import closure differs from the sources' imports (see above); the input stamp would not cover it"
    fi
    static_scalar_gate "$ir" "${modules[@]}"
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

# The import header of one Lean file, read token by token. A line is a header line when its first token (after any
# indentation and a CR) is `import`, `public`, `meta` or `prelude`. On a header line the accepted forms are
# `[public|meta] import M`, repeated in any layout on the line; `--` ends the line. M must be an OpenCDR module (a
# verifier input) or a module under Lean, Init or Std (not an input). Anything else on a header line aborts: a
# file the parser cannot read is refused, never guessed at. Prints the OpenCDR modules, one per line.
import_modules() {
    local file="$1" raw line tok state lineno=0
    local -a toks
    while IFS= read -r raw || [ -n "$raw" ]; do
        lineno=$((lineno + 1))
        line="${raw%$'\r'}"
        read -r -a toks <<<"$line" || true
        [ "${#toks[@]}" -gt 0 ] || continue
        case "${toks[0]}" in import | public | meta | prelude) ;; *) continue ;; esac
        state=start
        for tok in "${toks[@]}"; do
            case "$state:$tok" in
            *:--*) break ;;
            start:public | start:meta) state=mod ;;
            start:import | mod:import | after:import) state=name ;;
            name:*)
                if [[ "$tok" =~ ^OpenCDR(\.[A-Za-z_][A-Za-z0-9_]*)*$ ]]; then
                    printf '%s\n' "$tok"
                elif [[ ! "$tok" =~ ^(Lean|Init|Std)(\.[A-Za-z_][A-Za-z0-9_]*)*$ ]]; then
                    die "${file#"$REPO"/}:$lineno: import of '$tok' is neither an OpenCDR module nor Lean, Init or Std"
                fi
                state=after
                ;;
            *) die "${file#"$REPO"/}:$lineno: unclassified import line (token '$tok'): refusing to guess the closure" ;;
            esac
        done
        case "$state" in
        after) ;;
        *) die "${file#"$REPO"/}:$lineno: incomplete import line: refusing to guess the closure" ;;
        esac
    done <"$file"
}

# The modules of the verifier's import closure, sorted by discovery, breadth first from OpenCDRWasm, read from the
# sources' import headers. A proof-only module (Proofs/Sim, Audit, the cases) is not reachable.
closure_modules() {
    local -a queue=(OpenCDRWasm) order=()
    local i=0 module file next imports
    while [ "$i" -lt "${#queue[@]}" ]; do
        module="${queue[$i]}"
        i=$((i + 1))
        case " ${order[*]} " in *" $module "*) continue ;; esac
        order+=("$module")
        if [ "$module" = OpenCDRWasm ]; then
            file="$PROOFS/runtime/OpenCDRWasm.lean"
        else
            file="$PROOFS/$(echo "$module" | tr . /).lean"
        fi
        [ -f "$file" ] || die "no source for $module in the verifier's import closure"
        imports="$(import_modules "$file")" || die "cannot read the imports of ${file#"$REPO"/}"
        while IFS= read -r next; do
            [ -n "$next" ] && queue+=("$next")
        done <<<"$imports"
    done
    printf '%s\n' "${order[@]}"
}

# The source files of the verifier's import closure, one per line, relative to the repository (the closure of
# closure_modules). This list is what the input stamp hashes.
closure_sources() {
    local module
    closure_modules | while IFS= read -r module; do
        if [ "$module" = OpenCDRWasm ]; then
            echo "proofs/runtime/OpenCDRWasm.lean"
        else
            echo "proofs/$(echo "$module" | tr . /).lean"
        fi
    done
}

# The SHA-256 of the verifier's inputs (one line): the closure's sources, runtime/ (the glue and the wasm
# wrapper), the lakefile, the toolchain and its pin, and the scripts that build and check the module. The
# Makefile's stamp is rewritten from it, so a content change, never a timestamp, decides whether the module is
# rebuilt, and a proof-only edit (ir-proofs-t1t2-plan.md, slice A) leaves the stamp unchanged.
inputs_sha256() {
    (cd "$REPO" && {
        closure_sources
        find proofs/runtime -type f -not -path '*/.lake/*'
        printf '%s\n' proofs/lakefile.toml proofs/lake-manifest.json proofs/lean-toolchain \
            proofs/lean-toolchain.sha256 scripts/verifier-build.sh scripts/lean-toolchain-pin.sh \
            scripts/wasm_check.py scripts/verifier-smoke.py scripts/verifier_vectors.py \
            scripts/verifier-vectors.json
    } | LC_ALL=C sort -u | xargs sha256sum | manifest_digest)
}

main() {
    if [ "${1:-}" = "--inputs-sha256" ]; then
        inputs_sha256
        return 0
    fi
    if [ "${1:-}" = "--toolchain-digest" ]; then
        toolchain_pin_lines "$PROOFS"
        return 0
    fi
    mkdir -p "$CACHE"
    trap on_exit EXIT
    ensure_lean
    command -v lake >/dev/null || die "lake not found: install elan (https://github.com/leanprover/elan)"
    command -v uv >/dev/null || die "uv not found"
    read_tables_kind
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
