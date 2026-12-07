#!/usr/bin/env bash
# The spec mutants of docs/design/ir-proofs.md §5 (#131; #275 M1). Each patch under proofs/mutants/ breaks one rule of the
# Lean spec, and the build must then fail in a file the patch's `Killed-by:` line names: a theorem whose proof no longer
# goes through, or a kernel-evaluated case whose verdict flips.
#
# For each patch the script applies it to its own scratch copy of proofs/ (the build products are copied too, so the copy
# builds incrementally), then builds only the modules that the `Killed-by:` files name. A verdict is one of:
#   KILLED     the build fails, and its first error is in a file the patch names: the kill as listed
#   OUTSIDE    the build fails, and its first error is in another file
#   SURVIVED   the build passes: a missing case. Add the kernel case; never weaken the mutant.
#   STALE      the patch no longer applies exactly (no fuzz), or its Killed-by line names no file of the package
#   TIMED OUT  a build ran over the timeout
# The unmutated copy builds the same modules first and must pass, so an error already in the tree is never counted as a
# kill. The tree itself is never modified.
#
# Usage: scripts/proofs-mutants.sh [--workers N] [--timeout SEC] [NAME...]
#   NAME            a patch file name without .patch (default: every patch under proofs/mutants/)
#   --workers N     mutants in parallel (default 3). This toolchain's lake has no job-count flag: each build uses lake's own
#                   default (the cores), and the workers overlap the builds, which are mostly chains of one module's dependents.
#   --timeout SEC   the bound on each build, in seconds (default 1800).
# Scratch copies live under the cache directory, not /tmp (tmpfs is RAM). Prints one line per mutant in patch order, then
# a summary with the worker count used; exits non-zero when any mutant is not killed as listed.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
src="$root/proofs"
source "$root/scripts/lean-toolchain-pin.sh"
use_elan

workers=3
limit=1800
names=()

usage() {
    echo "usage: scripts/proofs-mutants.sh [--workers N] [--timeout SEC] [NAME...]" >&2
    exit 2
}

while [ "$#" -gt 0 ]; do
    case "$1" in
    --workers)
        [ "$#" -ge 2 ] || usage
        workers="$2"
        shift 2
        ;;
    --timeout)
        [ "$#" -ge 2 ] || usage
        limit="$2"
        shift 2
        ;;
    -*) usage ;;
    *)
        names+=("$1")
        shift
        ;;
    esac
done
case "$workers$limit" in
*[!0-9]*) usage ;;
esac
[ "$workers" -ge 1 ] && [ "$limit" -ge 1 ] || usage

command -v lake >/dev/null 2>&1 || { echo "proofs-mutants: lake not found (install the toolchain with elan)" >&2; exit 2; }
command -v patch >/dev/null 2>&1 || { echo "proofs-mutants: patch(1) not found" >&2; exit 2; }
command -v timeout >/dev/null 2>&1 || { echo "proofs-mutants: timeout(1) not found" >&2; exit 2; }

patches=()
if [ "${#names[@]}" -gt 0 ]; then
    for name in "${names[@]}"; do
        [ -f "$src/mutants/$name.patch" ] || { echo "proofs-mutants: no mutant $name (see proofs/mutants/)" >&2; exit 2; }
        patches+=("$src/mutants/$name.patch")
    done
else
    shopt -s nullglob
    patches=("$src"/mutants/*.patch)
    [ "${#patches[@]}" -gt 0 ] || { echo "proofs-mutants: no patch under proofs/mutants/" >&2; exit 2; }
fi

cache="${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/mutants"
mkdir -p "$cache"
work="$(mktemp -d "$cache/run.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/verdict"

# run_group LOG DIR LIMIT CMD...: runs CMD in DIR, in a session and process group of its own, under timeout LIMIT, with
# stdout and stderr in LOG, and returns its status. When CMD ends, the group is killed: a child that an elaborated module
# (an `initialize`) spawned and left running dies with it. A child that calls setsid() itself leaves the group, and this
# does not reach it (proofs/README.md states the boundary).
run_group() {
    local log="$1" dir="$2" limit="$3" pid status=0
    shift 3
    (cd "$dir" && exec setsid timeout "$limit" "$@") >"$log" 2>&1 &
    pid=$!
    wait "$pid" || status=$?
    kill -KILL -- "-$pid" 2>/dev/null || true
    # SIGKILL is asynchronous: return only when the group is empty (5 s at most).
    for _ in $(seq 50); do
        kill -0 -- "-$pid" 2>/dev/null || break
        sleep 0.1
    done
    return "$status"
}

# in_hunk PATCH FILE LINE: whether LINE of FILE (the patched side) lies in a hunk of PATCH.
in_hunk() {
    awk -v f="$2" -v n="$3" '
        /^\+\+\+ /{ cur = $2; sub(/^b\//, "", cur); next }
        /^@@ /{
            split($3, a, ",")
            s = substr(a[1], 2) + 0
            c = (a[2] == "" ? 1 : a[2] + 0)
            if (cur == f && n + 0 >= s && n + 0 < s + c) found = 1
        }
        END { exit (found ? 0 : 1) }' "$1"
}

# The `Killed-by:` files of a patch, one per line, each one checked to be a file of proofs/.
killers_of() {
    local patch="$1" f found=0
    while IFS= read -r f; do
        [ -n "$f" ] || continue
        if [ ! -f "$src/$f" ]; then
            echo "proofs-mutants: $(basename "$patch"): Killed-by names $f, which is not a file of proofs/" >&2
            return 1
        fi
        echo "$f"
        found=1
    done < <(sed -n 's/^Killed-by: //p' "$patch" | tr ' ' '\n')
    if [ "$found" -eq 0 ]; then
        echo "proofs-mutants: $(basename "$patch") has no Killed-by line" >&2
        return 1
    fi
}

# The module a file of the package is: OpenCDR/IR/Cases.lean -> OpenCDR.IR.Cases.
module_of() {
    local f="${1%.lean}"
    echo "${f//\//.}"
}

# verdict NAME STATUS TEXT [DETAIL]: the lines this mutant prints, and its status for the summary.
verdict() {
    local name="$1" status="$2" text="$3" detail="${4:-}"
    {
        printf '%-36s %-9s %s\n' "$name" "$status" "$text"
        if [ -n "$detail" ]; then
            printf '%-36s %-9s %s\n' "" "" "$detail"
        fi
    } >"$work/verdict/$name"
    echo "$status" >"$work/verdict/$name.status"
}

# One mutant, in its own scratch copy.
run_one() {
    local patch="$1" name copy log killers mods="" f status=0 hit loc file line stmt files other
    name="$(basename "$patch" .patch)"
    copy="$work/copy-$name"
    log="$work/$name.log"
    if ! killers="$(killers_of "$patch")"; then
        verdict "$name" STALE "its Killed-by line names no file of the package"
        return 0
    fi
    for f in $killers; do
        mods="$mods $(module_of "$f")"
    done
    killers_line="$(sed -n 's/^Killed-by: //p' "$patch")"
    cp -a "$src" "$copy"
    if ! patch --quiet --forward --batch --fuzz=0 -p1 -d "$copy" <"$patch" >"$log" 2>&1; then
        verdict "$name" STALE "the patch no longer applies"
        rm -rf -- "$copy"
        return 0
    fi
    run_group "$log" "$copy" "$limit" lake build $mods || status=$?
    if [ "$status" -eq 0 ]; then
        verdict "$name" SURVIVED "lake build of the named modules passed"
    elif [ "$status" -eq 124 ]; then
        verdict "$name" "TIMED OUT" "lake build ran over ${limit}s"
    else
        # Errors are `error: <file>:<line>:<col>: <message>`; the first one in a named file is the killer.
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
            files="$(sed -n -E 's/^error: ([^:]+\.lean):[0-9]+:.*/\1/p' "$log" | sort -u | tr '\n' ' ')"
            # A parse error inside the patched hunk means the mutant broke the syntax, not the rule it was meant to break:
            # OUTSIDE, unless the Killed-by line says `parse`.
            if printf '%s' "$hit" | grep -qE '^error: [^:]+:[0-9]+:[0-9]+: (unexpected token|expected )' &&
                in_hunk "$patch" "$file" "$line" && ! grep -qw parse <<<"$killers_line"; then
                verdict "$name" OUTSIDE "a parse error at $loc, inside the patched hunk: the mutant broke the syntax (name parse in its Killed-by line to accept it)"
            else
                verdict "$name" KILLED "$loc  $stmt" "errors in: $files"
            fi
        else
            other="$(grep -m1 -E '^error' "$log" || echo 'no error line in the build log')"
            verdict "$name" OUTSIDE "expected $killers; got: $other"
        fi
    fi
    rm -rf -- "$copy"
}

# The unmutated copy builds the modules the patches name, and must pass.
union=""
for patch in "${patches[@]}"; do
    if ! killers="$(killers_of "$patch")"; then
        exit 2
    fi
    for f in $killers; do
        union="$union $(module_of "$f")"
    done
done
union="$(echo "$union" | tr ' ' '\n' | sort -u | tr '\n' ' ')"
cp -a "$src" "$work/baseline"
if ! run_group "$work/baseline.log" "$work/baseline" "$limit" lake build $union; then
    echo "proofs-mutants: the unmutated proofs/ does not build (the modules the patches name); fix it first:" >&2
    grep -m5 -E '^error' "$work/baseline.log" >&2 || tail -5 "$work/baseline.log" >&2
    exit 2
fi
rm -rf -- "$work/baseline"

echo "proofs-mutants: ${#patches[@]} mutant(s), $workers worker(s) in parallel, ${limit} s per build"
start="$(date +%s)"
for patch in "${patches[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$workers" ]; do
        wait -n || true
    done
    run_one "$patch" &
done
wait || true

killed=0
failed=0
for patch in "${patches[@]}"; do
    name="$(basename "$patch" .patch)"
    if [ -f "$work/verdict/$name" ]; then
        cat "$work/verdict/$name"
        if [ "$(cat "$work/verdict/$name.status")" = KILLED ]; then
            killed=$((killed + 1))
        else
            failed=$((failed + 1))
        fi
    else
        printf '%-36s %-9s %s\n' "$name" ERROR "the worker wrote no verdict"
        failed=$((failed + 1))
    fi
done
elapsed=$(( $(date +%s) - start ))
echo "proofs-mutants: ${killed} killed, ${failed} not killed as listed, of ${#patches[@]}; ${workers} worker(s); ${elapsed} s"
[ "$failed" -eq 0 ]
