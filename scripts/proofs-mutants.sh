#!/usr/bin/env bash
# The spec mutants of docs/design/ir-proofs.md §5 (#131): each patch under proofs/mutants/ breaks one rule of the
# Lean spec, and `lake build` must then fail with an error in one of the files its `Killed-by:` line names (a
# theorem whose proof no longer goes through, or a kernel-evaluated case whose verdict flips). Each patch is applied
# to its own scratch copy of proofs/ (the build cache included) under mktemp; the tree is never modified.
#
# Usage: scripts/proofs-mutants.sh [NAME...]    (NAME: a patch file name without .patch; default: every patch)
# Prints one line per mutant, KILLED with the killing error, then a summary. Exits non-zero when any mutant
# SURVIVED (the build passed), is STALE (the patch no longer applies exactly, no fuzz), TIMED OUT, or was killed
# only OUTSIDE its listed files. The unmutated copy is built first and must pass, so an error already in the tree is
# never counted as a kill. MUTANT_TIMEOUT (seconds, default 1800) bounds each build.
# A survivor means a missing case: add the kernel case, never weaken the mutant.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
src="$root/proofs"
command -v lake >/dev/null 2>&1 || PATH="$HOME/.elan/bin:$PATH"
command -v lake >/dev/null 2>&1 || { echo "proofs-mutants: lake not found (install the toolchain with elan)" >&2; exit 2; }
command -v patch >/dev/null 2>&1 || { echo "proofs-mutants: patch(1) not found" >&2; exit 2; }
command -v timeout >/dev/null 2>&1 || { echo "proofs-mutants: timeout(1) not found" >&2; exit 2; }
limit="${MUTANT_TIMEOUT:-1800}"

work="$(mktemp -d "${TMPDIR:-/tmp}/opencdr-mutants.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT

if [ "$#" -gt 0 ]; then
    patches=()
    for name in "$@"; do
        [ -f "$src/mutants/$name.patch" ] || { echo "proofs-mutants: no mutant $name (see proofs/mutants/)" >&2; exit 2; }
        patches+=("$src/mutants/$name.patch")
    done
else
    shopt -s nullglob
    patches=("$src"/mutants/*.patch)
    [ "${#patches[@]}" -gt 0 ] || { echo "proofs-mutants: no patch under proofs/mutants/" >&2; exit 2; }
fi

# Baseline: the unmutated tree must build, or every mutant would look killed.
cp -a "$src" "$work/baseline"
if ! (cd "$work/baseline" && timeout "$limit" lake build) >"$work/baseline.log" 2>&1; then
    echo "proofs-mutants: the unmutated proofs/ does not build; fix it first:" >&2
    grep -m5 -E '^error' "$work/baseline.log" >&2 || tail -5 "$work/baseline.log" >&2
    exit 2
fi
rm -rf -- "$work/baseline"

killed=0
failed=0
for patch in "${patches[@]}"; do
    name="$(basename "$patch" .patch)"
    killers="$(sed -n 's/^Killed-by: //p' "$patch")"
    copy="$work/$name"
    log="$work/$name.log"
    cp -a "$src" "$copy"
    if ! patch --quiet --forward --batch --fuzz=0 -p1 -d "$copy" <"$patch" >"$log" 2>&1; then
        printf '%-36s STALE     the patch no longer applies\n' "$name"
        failed=$((failed + 1))
        rm -rf -- "$copy"
        continue
    fi
    status=0
    (cd "$copy" && timeout "$limit" lake build) >>"$log" 2>&1 || status=$?
    if [ "$status" -eq 0 ]; then
        printf '%-36s SURVIVED  lake build passed\n' "$name"
        failed=$((failed + 1))
        rm -rf -- "$copy"
        continue
    fi
    if [ "$status" -eq 124 ]; then
        printf '%-36s TIMEOUT   lake build ran over %ss\n' "$name" "$limit"
        failed=$((failed + 1))
        rm -rf -- "$copy"
        continue
    fi
    # Errors are `error: <file>:<line>:<col>: <message>`; the first one in a listed file is the killer.
    hit=""
    for f in $killers; do
        hit="$(grep -m1 -E "^error: \.?/?${f//./\\.}:[0-9]+" "$log" || true)"
        [ -n "$hit" ] && break
    done
    if [ -n "$hit" ]; then
        loc="$(printf '%s' "$hit" | sed -E 's/^error: ([^:]+:[0-9]+):.*/\1/')"
        file="${loc%%:*}"
        line="${loc##*:}"
        stmt="$(sed -n "${line}p" "$copy/$file" | sed -E 's/^[[:space:]]+//' | cut -c1-90)"
        printf '%-36s KILLED    %s  %s\n' "$name" "$loc" "$stmt"
        files="$(sed -n -E 's/^error: ([^:]+\.lean):[0-9]+:.*/\1/p' "$log" | sort -u | tr '\n' ' ')"
        printf '%-36s           errors in: %s\n' "" "$files"
        killed=$((killed + 1))
    else
        other="$(grep -m1 -E '^error' "$log" || echo 'no error line in the build log')"
        printf '%-36s OUTSIDE   expected %s; got: %s\n' "$name" "$killers" "$other"
        failed=$((failed + 1))
    fi
    rm -rf -- "$copy"
done

echo "proofs-mutants: ${killed} killed, ${failed} not killed as listed, of ${#patches[@]}"
[ "$failed" -eq 0 ]
