#!/usr/bin/env bash
# The mutants of the Lean spec and of the shipped verifier (docs/design/ir-proofs.md section 5; #131; #275 D2). Each patch
# under proofs/mutants/ breaks one rule. A mutant counts as killed only when the build of each group it names fails in a
# file that the group names:
#
#   spec mutants      `Killed-by: <file> [<file> ...]`: one group, any of the files (a theorem whose proof no longer goes
#                     through, or a kernel-evaluated case whose verdict flips). The build of each named module must fail
#                     in one of them.
#   verifier mutants  `Killed-by: case=<file> proof=<file>`: two groups, and BOTH must fail. The case group is a kernel-
#                     evaluated case file that does not import the proofs (`decide +kernel`, `Abi.run`); the proof group is
#                     the Sim module whose proof the mutated rule feeds. ADR-0004 (#87 amendment): a mutant killed by
#                     one group alone is SURVIVED-ONE-GROUP, and it fails the run.
#
# For each patch the script applies it to its own scratch copy of proofs/ (the build products are copied too, so the copy
# builds incrementally), then builds only the modules the groups name. A verdict is one of:
#   KILLED              every named group failed in a file it names
#   OUTSIDE             a group failed, but its first error is in another file
#   SURVIVED            no group failed: a missing case or lemma; add it, never weaken the mutant
#   SURVIVED-ONE-GROUP  one group failed and the other did not: the line says which one missed
#   STALE               the patch no longer applies exactly (no fuzz), or names no file of the package
#   TIMED OUT           a build ran over the timeout
# A group's first error that is a parse error in the patched hunk is OUTSIDE (the mutant broke the syntax, not the rule),
# unless the Killed-by line says `parse`. The unmutated copy builds the same modules first and must pass, so an error
# already in the tree is never counted as a kill. The tree itself is never modified.
#
# Usage: scripts/proofs-mutants.sh [--workers N] [--timeout SEC] [NAME...]
#   NAME            a patch file name without .patch (default: every patch; then proofs/mutants/MANIFEST must list them)
#   --workers N     mutants in parallel (default 3). This toolchain's lake has no job-count flag: each build uses lake's own
#                   default, and the workers overlap the builds.
#   --timeout SEC   the bound on each build, in seconds (default 1800).
# Every build runs in a process group that is killed when the build ends (proofs/README.md states the boundary). Scratch
# copies live under the cache directory, not /tmp (tmpfs is RAM). Prints one line per mutant in patch order, then a summary
# with the worker count used; exits non-zero when any mutant is not killed as listed.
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
command -v setsid >/dev/null 2>&1 || { echo "proofs-mutants: setsid(1) not found (the builds run in their own process groups)" >&2; exit 2; }

patches=()
if [ "${#names[@]}" -gt 0 ]; then
    for name in "${names[@]}"; do
        [ -f "$src/mutants/$name.patch" ] || { echo "proofs-mutants: no mutant $name (see proofs/mutants/)" >&2; exit 2; }
        patches+=("$src/mutants/$name.patch")
    done
else
    # The full set is the manifest's: a patch added, removed or renamed without the manifest is refused.
    manifest="$src/mutants/MANIFEST"
    [ -f "$manifest" ] || { echo "proofs-mutants: proofs/mutants/MANIFEST is missing (the expected names and count)" >&2; exit 2; }
    count="$(sed -n 's/^count //p' "$manifest")"
    listed="$(sed -n '/^count /!{/^$/!p}' "$manifest" | LC_ALL=C sort)"
    actual="$(cd "$src/mutants" && ls ./*.patch | sed -e 's#^\./##' -e 's/\.patch$//' | LC_ALL=C sort)"
    if [ "$listed" != "$actual" ]; then
        diff <(echo "$listed") <(echo "$actual") >&2 || true
        echo "proofs-mutants: proofs/mutants/MANIFEST does not list the patches present (the diff is above; '<' manifest only, '>' patch only)" >&2
        exit 1
    fi
    if [ "$(echo "$actual" | wc -l)" -ne "$count" ]; then
        echo "proofs-mutants: the manifest says $count patches, the directory has $(echo "$actual" | wc -l)" >&2
        exit 1
    fi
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
# stdout and stderr in LOG, and returns its status. When CMD ends, the group is killed (SIGKILL, and it returns once the
# group is empty): a child that an elaborated module (an `initialize`) spawned and left running dies with it. A child that
# calls setsid() itself leaves the group, and this does not reach it (proofs/README.md states the boundary).
run_group() {
    local log="$1" dir="$2" limit="$3" pid status=0
    shift 3
    (cd "$dir" && exec setsid timeout "$limit" "$@") >"$log" 2>&1 &
    pid=$!
    wait "$pid" || status=$?
    kill -KILL -- "-$pid" 2>/dev/null || true
    for _ in $(seq 50); do
        kill -0 -- "-$pid" 2>/dev/null || break
        sleep 0.1
    done
    return "$status"
}

# The Killed-by value of a patch: its line, with the group tokens (`case=`, `proof=`) or the file list.
killed_by_of() {
    sed -n 's/^Killed-by: //p' "$1"
}

# token_of LINE KEY: the value of the `KEY=` token of a Killed-by line (empty when absent).
token_of() {
    local tok
    for tok in $1; do
        case "$tok" in
        "$2="*) echo "${tok#"$2="}" ;;
        esac
    done | head -1
}

# The file names of a single-group Killed-by line, each one checked to be a file of proofs/.
single_files_of() {
    local f found=0
    for f in $1; do
        case "$f" in
        *=*) continue ;;
        esac
        if [ ! -f "$src/$f" ]; then
            echo "proofs-mutants: Killed-by names $f, which is not a file of proofs/" >&2
            return 1
        fi
        echo "$f"
        found=1
    done
    [ "$found" -eq 1 ]
}

# The module a file of the package is: OpenCDR/IR/Cases.lean -> OpenCDR.IR.Cases.
module_of() {
    local f="${1%.lean}"
    echo "${f//\//.}"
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

# group_check PATCH NAME LOG FILE CMDSTATUS: whether the build of a group failed in FILE. Prints `loc  stmt` on a kill, or
# `OUTSIDE:` followed by the reason, and returns 0 for a kill.
group_check() {
    local patch="$1" name="$2" log="$3" file="$4" status="$5" hit loc line stmt copy="$6" killed_line="$7"
    if [ "$status" -eq 0 ]; then
        echo "MISSED: its build passed"
        return 1
    fi
    hit="$(grep -m1 -E "^error: \.?/?${file//./\\.}:[0-9]+" "$log" || true)"
    if [ -z "$hit" ]; then
        echo "MISSED: no error in $file (the first error is elsewhere)"
        return 1
    fi
    loc="$(printf '%s' "$hit" | sed -E 's/^error: ([^:]+:[0-9]+):.*/\1/')"
    line="${loc##*:}"
    if printf '%s' "$hit" | grep -qE '^error: [^:]+:[0-9]+:[0-9]+: (unexpected token|expected )' &&
        in_hunk "$patch" "$file" "$line" && ! grep -qw parse <<<"$killed_line"; then
        echo "OUTSIDE: a parse error at $loc, inside the patched hunk: the mutant broke the syntax (name parse in its Killed-by line to accept it)"
        return 1
    fi
    stmt="$(sed -n "${line}p" "$copy/${loc%%:*}" | sed -E 's/^[[:space:]]+//' | cut -c1-90)"
    echo "$loc  $stmt"
    return 0
}

# One mutant, in its own scratch copy.
run_one() {
    local patch="$1" name copy log line mods f status=0 hit loc file files verdict_text
    local case_file proof_file cstatus=0 pstatus=0 cres pres
    name="$(basename "$patch" .patch)"
    copy="$work/copy-$name"
    log="$work/$name.log"
    line="$(killed_by_of "$patch")"
    if [ -z "$line" ]; then
        verdict "$name" STALE "the patch has no Killed-by line"
        return 0
    fi
    cp -a "$src" "$copy"
    if ! patch --quiet --forward --batch --fuzz=0 -p1 -d "$copy" <"$patch" >"$log" 2>&1; then
        verdict "$name" STALE "the patch no longer applies"
        rm -rf -- "$copy"
        return 0
    fi
    if [[ "$line" == *"case="* || "$line" == *"proof="* ]]; then
        case_file="$(token_of "$line" case)"
        proof_file="$(token_of "$line" proof)"
        if [ -z "$case_file" ] || [ -z "$proof_file" ] || [ ! -f "$src/$case_file" ] || [ ! -f "$src/$proof_file" ]; then
            verdict "$name" STALE "its Killed-by line must name an existing case= file and an existing proof= file"
            rm -rf -- "$copy"
            return 0
        fi
        # The case group first: it builds the verifier, the proof group reuses it.
        run_group "$log.case" "$copy" "$limit" lake build "$(module_of "$case_file")" || cstatus=$?
        run_group "$log.proof" "$copy" "$limit" lake build "$(module_of "$proof_file")" || pstatus=$?
        if [ "$cstatus" -eq 124 ] || [ "$pstatus" -eq 124 ]; then
            verdict "$name" "TIMED OUT" "a build ran over ${limit}s (case $cstatus, proof $pstatus)"
            rm -rf -- "$copy"
            return 0
        fi
        cres="$(group_check "$patch" "$name" "$log.case" "$case_file" "$cstatus" "$copy" "$line" || true)"
        pres="$(group_check "$patch" "$name" "$log.proof" "$proof_file" "$pstatus" "$copy" "$line" || true)"
        case "$cres" in
        MISSED* | OUTSIDE*) ;;
        *) cres="case: $cres" ;;
        esac
        case "$pres" in
        MISSED* | OUTSIDE*) ;;
        *) pres="proof: $pres" ;;
        esac
        if [[ "$cres" == "case: "* && "$pres" == "proof: "* ]]; then
            verdict "$name" KILLED "$cres" "$pres"
        elif [[ "$cres" == "case: "* ]]; then
            verdict "$name" SURVIVED-ONE-GROUP "the proof group missed: $pres" "the case group killed it: $cres"
        elif [[ "$pres" == "proof: "* ]]; then
            verdict "$name" SURVIVED-ONE-GROUP "the case group missed: $cres" "the proof group killed it: $pres"
        elif [[ "$cres" == OUTSIDE* || "$pres" == OUTSIDE* ]]; then
            verdict "$name" OUTSIDE "case: $cres; proof: $pres"
        else
            verdict "$name" SURVIVED "neither group failed in its file: case: $cres; proof: $pres"
        fi
    else
        if ! files="$(single_files_of "$line")"; then
            verdict "$name" STALE "its Killed-by line names no file of the package"
            rm -rf -- "$copy"
            return 0
        fi
        mods=""
        for f in $files; do
            mods="$mods $(module_of "$f")"
        done
        status=0
        run_group "$log" "$copy" "$limit" lake build $mods || status=$?
        if [ "$status" -eq 0 ]; then
            verdict "$name" SURVIVED "lake build of the named modules passed"
        elif [ "$status" -eq 124 ]; then
            verdict "$name" "TIMED OUT" "lake build ran over ${limit}s"
        else
            hit=""
            for f in $files; do
                hit="$(grep -m1 -E "^error: \.?/?${f//./\\.}:[0-9]+" "$log" || true)"
                [ -n "$hit" ] && break
            done
            if [ -n "$hit" ]; then
                loc="$(printf '%s' "$hit" | sed -E 's/^error: ([^:]+:[0-9]+):.*/\1/')"
                file="${loc%%:*}"
                local_line="${loc##*:}"
                if printf '%s' "$hit" | grep -qE '^error: [^:]+:[0-9]+:[0-9]+: (unexpected token|expected )' &&
                    in_hunk "$patch" "$file" "$local_line" && ! grep -qw parse <<<"$line"; then
                    verdict "$name" OUTSIDE "a parse error at $loc, inside the patched hunk: the mutant broke the syntax (name parse in its Killed-by line to accept it)"
                else
                    stmt="$(sed -n "${local_line}p" "$copy/$file" | sed -E 's/^[[:space:]]+//' | cut -c1-90)"
                    verdict_text="$(sed -n -E 's/^error: ([^:]+\.lean):[0-9]+:.*/\1/p' "$log" | sort -u | tr '\n' ' ')"
                    verdict "$name" KILLED "$loc  $stmt" "errors in: $verdict_text"
                fi
            else
                other="$(grep -m1 -E '^error' "$log" || echo 'no error line in the build log')"
                verdict "$name" OUTSIDE "expected $files; got: $other"
            fi
        fi
    fi
    rm -rf -- "$copy"
}

# Every module the patches name is built unmutated first, and must pass: an error already in the tree is no kill.
union=""
for patch in "${patches[@]}"; do
    line="$(killed_by_of "$patch")"
    if [[ "$line" == *"case="* ]]; then
        union="$union $(module_of "$(token_of "$line" case)") $(module_of "$(token_of "$line" proof)")"
    else
        if ! files="$(single_files_of "$line")"; then
            echo "proofs-mutants: $(basename "$patch"): its Killed-by line names no file of proofs/" >&2
            exit 2
        fi
        for f in $files; do
            union="$union $(module_of "$f")"
        done
    fi
done
union="$(echo "$union" | tr ' ' '\n' | sed '/^$/d' | LC_ALL=C sort -u | tr '\n' ' ')"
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
