# The Lean toolchain pin (#185). Sourced by scripts/verifier-build.sh and scripts/proofs.sh, after their `die`; it
# defines functions only. `PIN_TAG` (set by the caller) names the caller in the messages of the pin check.
#
# The trusted base includes the Lean toolchain: `lean` emits the C, its headers supply the inline code of lean.h, and
# its library carries the IR of the inlined Init code (the oleans). The digest is the SHA-256 of a manifest over the
# files of five roots under the toolchain prefix: `sha256  path` lines for the regular files, then `symlink  path  -> target`
# lines for the symlinks, each block in C order. Paths are relative and there are no timestamps, so the same toolchain
# gives the same digest on any machine that installs it. Clang, LLVM and glibc are outside the roots: the build compiles
# with the pinned wasi-sdk (SDK_SHA256), and `lean` only emits C.
#
# Trust on first use: the digest is that of the local install (x86_64 Linux), not an upstream release checksum. The
# pin file proofs/lean-toolchain.sha256 holds the toolchain name and the digest. The build checks them in its own work
# directory, under ELAN_TOOLCHAIN (the caller sets it from proofs/lean-toolchain), before it builds anything.

# bin/leanchecker is the kernel replay of `make proofs` (ADR-0004 decision 5): the replay is only as trusted as its binary.
TOOLCHAIN_ROOTS="bin/lean bin/lake bin/leanchecker include/lean lib/lean"

# The one helper of the sorted-manifest idiom (#185), shared with inputs_sha256: the SHA-256 of a manifest on standard
# input, as a bare hex digest.
manifest_digest() {
    sha256sum | cut -d' ' -f1
}

# The manifest of the toolchain installed at prefix $1: its regular files, then its symlinks, in C order.
toolchain_manifest() {
    local prefix="$1"
    [ -f "$prefix/bin/lean" ] || die "no Lean compiler under $prefix (expected bin/lean): install the toolchain with elan"
    (cd "$prefix" && {
        find $TOOLCHAIN_ROOTS -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum
        find $TOOLCHAIN_ROOTS -type l -print0 | LC_ALL=C sort -z | while IFS= read -r -d '' link; do
            printf 'symlink  %s  -> %s\n' "$link" "$(readlink -- "$link")"
        done
    })
}

toolchain_digest() {
    toolchain_manifest "$1" | manifest_digest
}

# The two lines of the pin file for the toolchain that lean in directory $1 resolves to (the `--toolchain-digest` mode).
toolchain_pin_lines() {
    local dir="$1" lean_prefix
    lean_prefix="$(cd "$dir" && lean --print-prefix)" || die "lean does not run in $dir: install the toolchain named in proofs/lean-toolchain"
    printf 'toolchain: %s\nsha256: %s\n' "$(tr -d '[:space:]' <"$dir/lean-toolchain")" "$(toolchain_digest "$lean_prefix")"
}

# Checks the toolchain that a build in directory $1 uses (a copy of proofs/, so the pin read is the one the build reads).
# lean and lake must resolve to the same prefix, and the installed toolchain must have the pinned name and digest.
check_toolchain_pin() {
    local dir="$1" name pinned_name pinned_digest lean_prefix lake_prefix actual why=""
    name="$(tr -d '[:space:]' <"$dir/lean-toolchain")"
    [ -f "$dir/lean-toolchain.sha256" ] || die "the toolchain pin is missing: proofs/lean-toolchain.sha256 (write it with scripts/verifier-build.sh --toolchain-digest > proofs/lean-toolchain.sha256)"
    pinned_name="$(sed -n 's/^toolchain: //p' "$dir/lean-toolchain.sha256")"
    pinned_digest="$(sed -n 's/^sha256: //p' "$dir/lean-toolchain.sha256")"
    lean_prefix="$(cd "$dir" && lean --print-prefix)" || die "lean does not run in $dir: is toolchain $name installed (elan toolchain install $name)?"
    lake_prefix="$(cd "$dir" && lake env printenv LEAN_SYSROOT)" || die "lake does not run in $dir: is toolchain $name installed?"
    actual="$(toolchain_digest "$lean_prefix")"
    if [ "$lean_prefix" != "$lake_prefix" ]; then
        why="lean and lake resolve to different prefixes (lean: $lean_prefix; lake: $lake_prefix)"
    fi
    if [ "$pinned_name" != "$name" ]; then
        why="${why:+$why; }the pin names $pinned_name and proofs/lean-toolchain names $name"
    fi
    if [ "$pinned_digest" != "$actual" ]; then
        why="${why:+$why; }the installed toolchain's digest differs from the pin"
    fi
    if [ -n "$why" ]; then
        local tag="${PIN_TAG:-verifier-build}"
        echo "$tag: the Lean toolchain used by this run does not match its pin (proofs/lean-toolchain.sha256)." >&2
        echo "$tag:   what differs: $why" >&2
        echo "$tag:   expected: toolchain $pinned_name, sha256 $pinned_digest" >&2
        echo "$tag:   actual:   toolchain $name at $lean_prefix, sha256 $actual" >&2
        if [ "$pinned_name" = "$name" ] && [ "$pinned_digest" != "$actual" ]; then
            echo "$tag: To fix: the installed $name has different files from the pinned build: reinstall it with elan" >&2
            echo "$tag:   (elan toolchain uninstall $name; elan toolchain install $name) and run again." >&2
        else
            echo "$tag: To fix: install the toolchain named in proofs/lean-toolchain with elan, and run again." >&2
        fi
        echo "$tag:   Or, if the change was reviewed and is intended, regenerate the pin:" >&2
        echo "$tag:   scripts/verifier-build.sh --toolchain-digest > proofs/lean-toolchain.sha256" >&2
        die "the Lean toolchain does not match its pin; nothing was built or checked"
    fi
}

# Where the Lean tools live (#275 S2): `use_elan` puts elan's bin directory on PATH when it is installed; the callers
# (scripts/verifier-build.sh, scripts/proofs.sh, scripts/proofs-mutants.sh) all start with it.
use_elan() {
    if [ -d "$HOME/.elan/bin" ]; then
        PATH="$HOME/.elan/bin:$PATH"
        export PATH
    fi
}

# The elan release that installs the toolchain, pinned by SHA-256 (#185). `ensure_lean` installs it when `lake` is
# absent, on Linux x86_64 only; anywhere else it does nothing and the caller's check reports the missing `lake`.
ELAN_VERSION="v4.5.0"
ELAN_ARCHIVE="elan-x86_64-unknown-linux-gnu.tar.gz"
ELAN_SHA256="797beeb1244d07a6887942f85b32b5c03339c5a69adbb24ffa6ca747eb6bd5e4"

# The cache of the Lean tools and the wasi-sdk archive, outside the repository (never under /tmp: tmpfs is RAM).
lean_cache_dir() {
    printf '%s\n' "${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/verifier"
}

ensure_lean() {
    use_elan
    command -v lake >/dev/null && return 0
    [ "$(uname -s)-$(uname -m)" = "Linux-x86_64" ] || return 0
    local cache archive partial unpack
    cache="$(lean_cache_dir)"
    archive="$cache/elan/$ELAN_ARCHIVE"
    echo "${PIN_TAG:-verifier-build}: lake not found; installing elan $ELAN_VERSION into \$HOME/.elan" >&2
    if [ ! -f "$archive" ]; then
        mkdir -p "$cache/elan"
        partial="$(mktemp -d "$cache/elan/fetch.XXXXXX")"
        curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
            -o "$partial/archive.tar.gz" \
            "https://github.com/leanprover/elan/releases/download/$ELAN_VERSION/$ELAN_ARCHIVE" ||
            die "could not fetch elan $ELAN_VERSION"
        mv "$partial/archive.tar.gz" "$archive"
        rmdir "$partial"
    fi
    echo "$ELAN_SHA256  $archive" | sha256sum -c --status - ||
        die "elan archive $archive does not match the pinned SHA-256 (delete it and retry)"
    unpack="$(mktemp -d "$cache/elan/unpack.XXXXXX")"
    tar -xzf "$archive" -C "$unpack" --no-same-owner || die "could not unpack $archive"
    "$unpack/elan-init" -y --no-modify-path --default-toolchain none || die "elan-init failed"
    rm -rf "$unpack"
    use_elan
}

# The import reader (#275 S2): prints every module that a Lean source file imports, one per line, in file order, for
# any root. The header is read token by token: a header line starts (after any indentation and a CR) with `import`,
# `public`, `meta` or `prelude`; on it `[public|meta] import M` repeats in any layout, and `--` ends the line. Anything
# else on a header line aborts with the file and line, so a file the reader cannot read never drops a module from a
# closure. The callers decide which roots they accept.
lean_imports() {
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
                [[ "$tok" =~ ^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)*$ ]] ||
                    die "$file:$lineno: import of '$tok' is not a module name: refusing to guess the closure"
                printf '%s\n' "$tok"
                state=after
                ;;
            *) die "$file:$lineno: unclassified import line (token '$tok'): refusing to guess the closure" ;;
            esac
        done
        case "$state" in
        after) ;;
        *) die "$file:$lineno: incomplete import line: refusing to guess the closure" ;;
        esac
    done <"$file"
}
