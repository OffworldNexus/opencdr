# The Lean toolchain pin (#185). Sourced by scripts/verifier-build.sh, after its `die`; it defines functions only.
#
# The trusted base includes the Lean toolchain: `lean` emits the C, its headers supply the inline code of lean.h, and
# its library carries the IR of the inlined Init code (the oleans). The digest is the SHA-256 of a manifest over the
# files of four roots under the toolchain prefix: `sha256  path` lines for the regular files, then `symlink  path  -> target`
# lines for the symlinks, each block in C order. Paths are relative and there are no timestamps, so the same toolchain
# gives the same digest on any machine that installs it. Clang, LLVM and glibc are outside the roots: the build compiles
# with the pinned wasi-sdk (SDK_SHA256), and `lean` only emits C.
#
# Trust on first use: the digest is that of the local install (x86_64 Linux), not an upstream release checksum. The
# pin file proofs/lean-toolchain.sha256 holds the toolchain name and the digest. The build checks them in its own work
# directory, under ELAN_TOOLCHAIN (the caller sets it from proofs/lean-toolchain), before it builds anything.

TOOLCHAIN_ROOTS="bin/lean bin/lake include/lean lib/lean"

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
        echo "verifier-build: the Lean toolchain used by this build does not match its pin (proofs/lean-toolchain.sha256)." >&2
        echo "verifier-build:   what differs: $why" >&2
        echo "verifier-build:   expected: toolchain $pinned_name, sha256 $pinned_digest" >&2
        echo "verifier-build:   actual:   toolchain $name at $lean_prefix, sha256 $actual" >&2
        if [ "$pinned_name" = "$name" ] && [ "$pinned_digest" != "$actual" ]; then
            echo "verifier-build: To fix: the installed $name has different files from the pinned build: reinstall it with elan" >&2
            echo "verifier-build:   (elan toolchain uninstall $name; elan toolchain install $name) and build again." >&2
        else
            echo "verifier-build: To fix: install the toolchain named in proofs/lean-toolchain with elan, and build again." >&2
        fi
        echo "verifier-build:   Or, if the change was reviewed and is intended, regenerate the pin:" >&2
        echo "verifier-build:   scripts/verifier-build.sh --toolchain-digest > proofs/lean-toolchain.sha256" >&2
        die "the Lean toolchain does not match its pin; the build stopped before compiling anything"
    fi
}
