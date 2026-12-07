#!/usr/bin/env bash
# The Lean gate of `make proofs` (ADR-0004 decision 6; docs/design/ir-proofs-t1t2-plan.md section 3; #275). The steps run
# in this order, cheapest first. Each prints `proofs: <step> ... ok (<s> s)`. A failure prints `FAIL`, then what failed,
# what was expected and what to change; the run stops at the first failure with a non-zero exit.
#
#   toolchain   lake and the kill tools are present (elan is installed when absent), the installed Lean is the pinned one
#               (scripts/lean-toolchain-pin.sh), and the pinned kernel checker bin/leanchecker is there
#   statements  the pinned files hash to proofs/statements.sha256. The hashes, the expected report and the expected
#               lists are copied into the run here, so a later change to them is seen
#   checker     proofs/Checker.lean is built OUT OF TREE, in a temporary directory, with the pinned toolchain; its binary's
#               hash is recorded, and the checker's own olean is replayed. Nothing of the package is built here
#   build       lake build --wfail (the default targets OpenCDR and Gate; no warning, no sorry), in a process group
#               that is killed when the build ends
#   report      the pinned files and the checker binary are unchanged since they were recorded; the checker runs over the
#               package's built oleans; its report, and the hash of the closure it dumps, equal proofs/gate-expected.txt
#   gate        lake env lean Gate.lean prints exactly the eight `gate checked` lines, then the package axiom line
#   kernel      leanchecker replays every module Lake built (every .olean), except the umbrella OpenCDR (imports only);
#               every import of every source file is Lean, Init, Std, Lake or a module Lake built
#   tables      tools/gen_ucd_tables.py --check: the generated tables are those of the pinned UCD 18.0.0
#   mutants     scripts/proofs-mutants.sh: every spec mutant of proofs/mutants/ is killed, each build naming only the
#               modules its patch's Killed-by line names (three workers; see that script's header)
#   verifier    dist/verifier/verifier.wasm is current; the step says whether this run rebuilt it
#   pins        the pinned files still hash to what the statements step recorded (any step may have rewritten one)
#
# Usage:
#   bash scripts/proofs.sh                      the gate: every step, in order (`make proofs` runs exactly this)
#   bash scripts/proofs.sh --only STEP          one step, a development aid: the summary says it is not a gate result
#   bash scripts/proofs.sh --update-statements  rebuild the package and the checker, rewrite proofs/gate-expected.txt, then
#                                               proofs/statements.sha256. A change to a pinned file then shows in review
#                                               as a diff of its pin.
#
# Boundary (proofs/README.md has the full statement): building the package elaborates every unpinned Lean file under
# proofs/, and elaboration runs arbitrary code. The steps therefore kill the process group of each build, and the
# checker that decides the report is built and run outside the tree, over the package's oleans, and it imports
# Lean only. A child that calls setsid() leaves a process group, and nothing here reaches it; unpinned sources need a
# human review. No environment switches. The network is used only by the verifier step, and only when the wasi-sdk
# archive (or elan, on a bare machine) is not cached.
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
proofs="$root/proofs"
PIN_TAG=proofs
STEP=""
work=""
checker_dir=""
checker_bin=""
checker_sha=""
STEPS=(toolchain statements checker build report gate kernel tables mutants verifier pins)
# The `gate checked` lines of proofs/Gate.lean in order, and the package axiom line that Gate.lean's own
# `#assert_package_axioms` prints (the OpenCDR-prefixed theorems). Both are pinned with this script.
GATE_CHECKS=(
    "gate checked OpenCDR.Gate.t1_t2"
    "gate checked OpenCDR.Gate.v1_wellFormed"
    "gate checked OpenCDR.Gate.exports_eq"
    "gate checked OpenCDR.Gate.exports_t1_t2"
    "gate checked OpenCDR.Gate.gray8_accepted"
    "gate checked OpenCDR.IR.canonical"
    "gate checked OpenCDR.IR.safeIRb_iff"
    "gate checked OpenCDR.IR.text_bidi_contained"
)
GATE_AXIOM_LINE="package axioms: 2000 theorems use only the standard axioms"

usage() {
    echo "usage: scripts/proofs.sh [--only STEP | --update-statements]" >&2
    echo "       STEP: ${STEPS[*]}" >&2
    exit 2
}

# The failure of the running step: the status word, then the message under the step's name, then exit 1.
fail() {
    echo "FAIL"
    echo "proofs: ${STEP:-startup}: $*" >&2
    exit 1
}

# A failure outside a step (usage, a missing file) reports plainly; inside a step it is a step failure.
die() {
    if [ -n "$STEP" ]; then
        fail "$@"
    fi
    echo "proofs: $*" >&2
    exit 1
}

# The Lean toolchain pin: the manifest and digest, check_toolchain_pin, use_elan, ensure_lean and the import reader (#185,
# #275 S2). The functions are shared with scripts/verifier-build.sh; PIN_TAG names this script in their messages.
source "$root/scripts/lean-toolchain-pin.sh"
use_elan
export ELAN_TOOLCHAIN="$(tr -d '[:space:]' <"$proofs/lean-toolchain")"

# The files the statement pin covers (ADR-0004 decision 6): the statements the sign-off names, the default targets, the
# toolchain pin, the scripts of this gate and the checker with its expected report, and every spec mutant patch.
statement_files() {
    printf '%s\n' \
        proofs/OpenCDR/IR/Wire.lean \
        proofs/OpenCDR/IR/Abi.lean \
        proofs/OpenCDR/IR/Spec.lean \
        proofs/OpenCDR/IR/Text.lean \
        proofs/OpenCDR/IR/Tables.lean \
        proofs/OpenCDR/IR/Tables/V1.lean \
        proofs/OpenCDR/IR/Theorems.lean \
        proofs/OpenCDR/Audit.lean \
        proofs/OpenCDR/IR/AuditCases.lean \
        proofs/OpenCDR/IR/VerifierKillCases.lean \
        proofs/Gate.lean \
        proofs/Checker.lean \
        proofs/gate-expected.txt \
        proofs/lakefile.toml \
        proofs/lake-manifest.json \
        proofs/lean-toolchain \
        proofs/lean-toolchain.sha256 \
        scripts/lean-toolchain-pin.sh \
        scripts/verifier-build.sh \
        scripts/proofs.sh \
        scripts/proofs-mutants.sh
    local patch
    for patch in "$proofs"/mutants/*.patch; do
        [ -f "$patch" ] || continue
        printf 'proofs/mutants/%s\n' "$(basename "$patch")"
    done
    echo proofs/mutants/MANIFEST
}

# The source file of a module of the package (the lakefile's srcDir for OpenCDRWasm is runtime/).
module_file() {
    case "$1" in
    OpenCDR) echo "$proofs/OpenCDR.lean" ;;
    Gate) echo "$proofs/Gate.lean" ;;
    Checker) echo "$proofs/Checker.lean" ;;
    OpenCDRWasm) echo "$proofs/runtime/OpenCDRWasm.lean" ;;
    OpenCDR.*) echo "$proofs/$(echo "$1" | tr . /).lean" ;;
    *) return 1 ;;
    esac
}

# The modules Lake built: one name per .olean under proofs/.lake/build/lib/lean, sorted. A module without a source file
# is a stale object of a removed file, and fails the step rather than being replayed silently.
built_modules() {
    local lib="$proofs/.lake/build/lib/lean"
    [ -d "$lib" ] || return 1
    (cd "$lib" && find . -name '*.olean' -print) | sed -e 's#^\./##' -e 's#\.olean$##' -e 's#/#.#g' | LC_ALL=C sort
}

# run_group LOG DIR LIMIT CMD...: runs CMD in DIR, in a session and process group of its own, under timeout LIMIT, with
# stdout and stderr in LOG, and returns its status. When CMD ends, the group is killed: a child that an elaborated module
# (an `initialize`) spawned and left running dies with it. A child that calls setsid() itself leaves the group, and this
# does not reach it (the boundary is stated at the top of this script).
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

# Retries taken by replay_once in the current step (the kernel step prints the count in its summary).
REPLAY_RETRIES=0

# replay_once NAME LOG DIR LIMIT CMD...: one full leanchecker replay, with at most two attempts. A signal status (128 and
# above) is a crash, which gives no verdict, so the replay runs once more; the first attempt's log is kept as LOG.died.
# A full replay that returns 0 is a verdict, since leanchecker returns 0 only after checking every declaration. Any other
# non-zero status is leanchecker's own verdict, and it is never retried.
replay_once() {
    local name="$1" log="$2" dir="$3" limit="$4" status=0
    shift 4
    run_group "$log" "$dir" "$limit" "$@" || status=$?
    if [ "$status" -ge 128 ]; then
        echo "proofs:   leanchecker died with $(status_word "$status") on $name; retrying once (a crash gives no verdict; a full replay does)" >&2
        mv "$log" "$log.died"
        REPLAY_RETRIES=$((REPLAY_RETRIES + 1))
        status=0
        run_group "$log" "$dir" "$limit" "$@" || status=$?
    fi
    return "$status"
}

# The package's lakefile resolves the toolchain's prefix; the checker's replay and the kernel replay use it.
sysroot_of() {
    (cd "$proofs" && lake env printenv LEAN_SYSROOT)
}

# status_word STATUS: an exit status with its usual meaning. Above 128 the status is a signal (128 + n): 137 is SIGKILL,
# which the kernel sends when it runs out of memory, and 139 is SIGSEGV.
status_word() {
    case "$1" in
    124) echo "124 (timeout: the process ran over its limit)" ;;
    126) echo "126 (not executable)" ;;
    127) echo "127 (command not found)" ;;
    134) echo "134 (SIGABRT)" ;;
    137) echo "137 (SIGKILL: most often the kernel's out-of-memory killer)" ;;
    139) echo "139 (SIGSEGV: the process crashed)" ;;
    *)
        if [ "$1" -gt 128 ]; then
            echo "$1 (signal $(($1 - 128)))"
        else
            echo "$1"
        fi
        ;;
    esac
}

# replay_failure NAME STATUS LOG: what a failed replay leaves to diagnose it: the exit status with its meaning, the
# toolchain, the memory and stack limits, and the last lines of its output. An empty output is said to be empty.
replay_failure() {
    local name="$1" status="$2" log="$3" sysroot memory
    sysroot="$(sysroot_of 2>/dev/null || echo unknown)"
    memory="$(awk '/^(MemTotal|MemAvailable):/ { printf "%s %s kB  ", $1, $2 }' /proc/meminfo 2>/dev/null || true)"
    echo "proofs:   $name: exit status $(status_word "$status")" >&2
    echo "proofs:   toolchain prefix: $sysroot" >&2
    echo "proofs:   memory: ${memory:-unknown}; stack limit: $(ulimit -s 2>/dev/null || echo unknown) kB" >&2
    if [ -s "$log" ]; then
        echo "proofs:   the last 40 lines of its output:" >&2
        tail -n 40 "$log" | sed 's/^/proofs:     /' >&2
    else
        echo "proofs:   its output is empty: it printed nothing before it exited (a signal kill prints nothing)" >&2
    fi
}

# The statement pin as it is now: one line per covered file, `sha  path` (or `(missing)  path`).
pins_now() {
    local p
    while IFS= read -r p; do
        if [ -f "$root/$p" ]; then
            echo "$(sha256sum "$root/$p" | cut -d' ' -f1)  $p"
        else
            echo "(missing)  $p"
        fi
    done < <(statement_files)
}

# The snapshot is taken once, after the statement pin has been checked, and holds the hashes and the expected report.
# Every later check compares the tree with it, so a pinned file rewritten during the run is seen.
take_snapshot() {
    pins_now >"$work/pins.snapshot"
    if [ ! -f "$proofs/gate-expected.txt" ]; then
        fail "proofs/gate-expected.txt is missing. What to change: bash scripts/proofs.sh --update-statements, then review it."
    fi
    cp -- "$proofs/gate-expected.txt" "$work/gate-expected.txt"
}

ensure_snapshot() {
    [ -f "$work/pins.snapshot" ] || take_snapshot
}

check_snapshot() {
    local when="$1"
    ensure_snapshot
    if ! diff -u "$work/pins.snapshot" <(pins_now) >"$work/snapshot.diff"; then
        head -c 4000 "$work/snapshot.diff" >&2
        fail "a pinned file changed $when (the diff is above). This run does not rewrite pinned files, so something else did: an elaborated module or another process. Run the gate again; a deliberate change is a reviewed bash scripts/proofs.sh --update-statements."
    fi
}

# The gate checker, built out of tree from its pinned source (step checker). Its directory is a fresh temporary one, with
# the pinned toolchain file and nothing else of the package: the binary depends on Lean alone.
build_checker() {
    local dir
    if [ -n "$checker_bin" ]; then
        return 0
    fi
    dir="$work/checker"
    mkdir -p "$dir"
    cp -- "$proofs/Checker.lean" "$proofs/lean-toolchain" "$dir/"
    cat >"$dir/lakefile.toml" <<'EOF'
name = "gate-checker"
version = "0.1.0"
defaultTargets = ["checker"]

[[lean_exe]]
name = "checker"
root = "Checker"
EOF
    if ! run_group "$work/checker-build.log" "$dir" 1800 lake build checker; then
        tail -40 "$work/checker-build.log" >&2
        fail "the out-of-tree checker did not build (above)"
    fi
    checker_bin="$dir/.lake/build/bin/checker"
    [ -x "$checker_bin" ] || fail "the out-of-tree build left no checker binary at $checker_bin"
    checker_dir="$dir"
    checker_sha="$(sha256sum "$checker_bin" | cut -d' ' -f1)"
}

# The checker's report of the package, in $work/checker.report: its output, then the hash of the closure dump. It reads the
# package's built oleans only (LEAN_PATH), and it exits non-zero on a missing statement, a non-standard axiom or a declared
# axiom.
run_checker() {
    local rc=0
    run_group "$work/checker.out" "$work" 1800 env LEAN_PATH="$proofs/.lake/build/lib/lean" "$checker_bin" "$work/closure.dump" || rc=$?
    if [ "$rc" -ne 0 ]; then
        replay_failure "the gate checker" "$rc" "$work/checker.out"
        fail "the gate checker reports a problem (above): a statement is missing, depends on a non-standard axiom, or the package declares an axiom, or the checker was killed"
    fi
    {
        cat "$work/checker.out"
        printf 'closure dump sha256 %s\n' "$(sha256sum "$work/closure.dump" | cut -d' ' -f1)"
    } >"$work/checker.report"
}

# Checks the output of `lake env lean Gate.lean` (in file $1): the eight `gate checked` lines in order, then the package
# axiom line. These lines are a belt: a package module can override `#gate_check`, so the checker is the check.
check_gate_lines() {
    local file="$1" i line expect bad=0 count
    local -a got=()
    mapfile -t got <"$file"
    count="${#got[@]}"
    for ((i = 0; i <= ${#GATE_CHECKS[@]}; i++)); do
        line="${got[i]-}"
        if [ "$i" -lt "${#GATE_CHECKS[@]}" ]; then
            expect="${GATE_CHECKS[i]}"
        else
            expect="$GATE_AXIOM_LINE"
        fi
        if [ "$line" != "$expect" ]; then
            echo "proofs:   output line $((i + 1)): expected: $expect" >&2
            echo "proofs:                       actual:   ${line:-(no line)}" >&2
            bad=$((bad + 1))
        fi
    done
    for ((i = ${#GATE_CHECKS[@]} + 1; i < count; i++)); do
        echo "proofs:   output line $((i + 1)): unexpected: ${got[i]}" >&2
        bad=$((bad + 1))
    done
    [ "$bad" -eq 0 ]
}

step_toolchain() {
    ensure_lean >"$work/elan.log" 2>&1 || { cat "$work/elan.log" >&2; fail "lake is absent and elan could not be installed (above)"; }
    use_elan
    command -v lake >/dev/null || fail "lake is not on PATH: install elan (https://github.com/leanprover/elan)"
    command -v setsid >/dev/null && command -v timeout >/dev/null ||
        fail "setsid and timeout are needed (util-linux and coreutils): the gate kills the process group of each build"
    check_toolchain_pin "$proofs"
    local sysroot
    sysroot="$(sysroot_of)" || fail "lake does not run in proofs/: is the toolchain in proofs/lean-toolchain installed?"
    [ -x "$sysroot/bin/leanchecker" ] ||
        fail "no bin/leanchecker in the toolchain at $sysroot: the kernel replay needs the pinned checker. What to change: reinstall the toolchain named in proofs/lean-toolchain with elan."
}

step_statements() {
    local pins="$proofs/statements.sha256" path expect actual bad=0
    [ -f "$pins" ] || fail "the statement pin is missing: proofs/statements.sha256. What to change: bash scripts/proofs.sh --update-statements, then review the new file."
    if ! diff <(statement_files | sort) <(awk '{ print $2 }' "$pins" | sort) >"$work/paths.diff"; then
        cat "$work/paths.diff" >&2
        fail "the pinned paths in proofs/statements.sha256 differ from the files this gate covers (the diff is above; '<' is covered and not pinned, '>' is pinned and not covered). What to change: bash scripts/proofs.sh --update-statements, then review the diff of proofs/statements.sha256."
    fi
    while IFS= read -r path; do
        expect="$(awk -v p="$path" '$2 == p { print $1 }' "$pins")"
        if [ -f "$root/$path" ]; then
            actual="$(sha256sum "$root/$path" | cut -d' ' -f1)"
        else
            actual="(missing)"
        fi
        if [ "$actual" != "$expect" ]; then
            echo "proofs:   changed: $path" >&2
            echo "proofs:     expected: $expect" >&2
            echo "proofs:     actual:   $actual" >&2
            bad=$((bad + 1))
        fi
    done < <(statement_files)
    [ "$bad" -eq 0 ] || fail "$bad pinned file(s) changed (above). What to change: if the edit is intended and reviewed, run bash scripts/proofs.sh --update-statements and show the diff of proofs/statements.sha256 for the sign-off (ADR-0004 decision 6). If it is not intended, revert the edit."
    take_snapshot
}

step_checker() {
    local sysroot
    build_checker
    sysroot="$(sysroot_of)" || fail "lake does not run in proofs/"
    local status=0
    replay_once "the out-of-tree checker (Checker)" "$work/checker-replay.log" "$checker_dir" 1800 env LEAN_PATH="$checker_dir/.lake/build/lib/lean" "$sysroot/bin/leanchecker" Checker || status=$?
    if [ "$status" -ne 0 ]; then
        replay_failure "kernel replay of the out-of-tree checker (Checker)" "$status" "$work/checker-replay.log"
        fail "the kernel replay of the out-of-tree checker failed (above)"
    fi
    printf 'built out of tree, sha256 %s, replayed; ' "${checker_sha:0:16}"
}

step_build() {
    if ! run_group "$work/build.log" "$proofs" 7200 lake build --wfail; then
        tail -40 "$work/build.log" >&2
        fail "lake build --wfail failed (the last lines are above). A warning fails it: fix the warning. Never add a sorry or a native tactic."
    fi
}

step_report() {
    ensure_snapshot
    build_checker
    check_snapshot "during the package build"
    if [ "$(sha256sum "$checker_bin" | cut -d' ' -f1)" != "$checker_sha" ]; then
        fail "the out-of-tree checker binary changed after it was built: refusing to run it"
    fi
    run_checker
    if ! diff -u "$work/gate-expected.txt" "$work/checker.report" >"$work/checker.diff"; then
        head -c 6000 "$work/checker.diff" >&2
        fail "the checker's report differs from proofs/gate-expected.txt (the diff is above). What to change: if a statement, or a definition it depends on, changed on purpose, run bash scripts/proofs.sh --update-statements and show the diff of proofs/gate-expected.txt for the sign-off. If not, revert the edit."
    fi
    printf '8 statements, %s package theorems, closure hash matches; ' "$(sed -n 's/^  theorems //p' "$work/checker.report")"
}

step_gate() {
    local out="$work/gate.out"
    if ! run_group "$out" "$proofs" 1800 lake env lean Gate.lean; then
        tail -40 "$out" >&2
        fail "lake env lean Gate.lean exited non-zero (the output is above)"
    fi
    check_gate_lines "$out" ||
        fail "the lines Gate.lean printed differ from the expected ones (above). What to change: restore the #gate_check line or the check that failed in proofs/Gate.lean. The expected lines are pinned with this script."
}

step_kernel() {
    local m bad=0 checked=0 built src imports top f status
    REPLAY_RETRIES=0
    built="$work/built.txt"
    built_modules >"$built" || fail "no build output under proofs/.lake/build/lib/lean (the build step did not run?)"
    # Every source import must be a Lean, Init, Std or Lake module, or one Lake built. The reader refuses any line it
    # cannot parse, so an import can not hide from this check.
    while IFS= read -r f; do
        imports="$(lean_imports "$f")" || fail "cannot read the imports of ${f#"$root"/} (above)"
        while IFS= read -r m; do
            [ -n "$m" ] || continue
            top="${m%%.*}"
            case "$top" in
            Init | Std | Lean | Lake) continue ;;
            esac
            grep -qxF "$m" "$built" || fail "${f#"$root"/} imports $m, which is neither Init, Std, Lean, Lake nor a module Lake built"
        done <<<"$imports"
    done < <(find "$proofs" -name '*.lean' -not -path "$proofs/.lake/*" | LC_ALL=C sort)
    while IFS= read -r m; do
        src="$(module_file "$m")" || fail "built module $m has no source mapping (a new module root? update module_file)"
        [ -f "$src" ] || fail "built module $m has no source file (a stale object of a removed file: delete proofs/.lake, then build again)"
        if [ "$m" = OpenCDR ]; then
            # The umbrella declares nothing; leanchecker segfaults on it (exit 139, measured on v4.36.0), so its imports
            # are replayed one by one. The file must hold imports only, or a declaration would go unchecked.
            grep -qvE '^(import [A-Za-z0-9_.]+)?$' "$src" &&
                fail "proofs/OpenCDR.lean declares something, and leanchecker cannot replay the umbrella module (it segfaults on it). What to change: move the declaration into a module of its own."
            continue
        fi
        checked=$((checked + 1))
        status=0
        replay_once "$m" "$work/kernel.log" "$proofs" 1800 lake env leanchecker "$m" || status=$?
        if [ "$status" -ne 0 ]; then
            echo "proofs:   kernel replay failed for $m" >&2
            replay_failure "replay of $m" "$status" "$work/kernel.log"
            bad=$((bad + 1))
        fi
    done <"$built"
    [ "$bad" -eq 0 ] || fail "$bad module(s) failed the kernel replay (above)"
    printf '%s modules replayed (%s retried after a crash); ' "$checked" "$REPLAY_RETRIES"
}

step_tables() {
    (cd "$root" && uv run --no-project tools/gen_ucd_tables.py --check) >"$work/tables.log" 2>&1 ||
        { tail -20 "$work/tables.log" >&2; fail "the generated tables differ from the pinned UCD 18.0.0 generation (above). What to change: regenerate them with tools/gen_ucd_tables.py and review the diff. If the UCD cache is absent the generator needs the network: this step fails and never skips."; }
}

step_mutants() {
    (cd "$root" && bash scripts/proofs-mutants.sh) >"$work/mutants.log" 2>&1 ||
        { tail -30 "$work/mutants.log" >&2; fail "a spec mutant survived, was not killed where its patch lists, or timed out (above)"; }
    printf '%s; ' "$(tail -1 "$work/mutants.log")"
}

# The verifier module is current, or this step rebuilds it. "Rebuilt" is reported when the input stamp's content or the
# module's modification time changed across the make call: the stamp is rewritten only when its inputs changed, and the
# module is rewritten only when the stamp is newer than it.
step_verifier() {
    local dir="$root/dist/verifier" before_stamp after_stamp before_mtime after_mtime state=current
    before_stamp="$(cat "$dir/.inputs.sha256" 2>/dev/null || echo none)"
    before_mtime="$(stat -c %Y "$dir/verifier.wasm" 2>/dev/null || echo none)"
    if ! run_group "$work/verifier.log" "$root" 7200 make --no-print-directory dist/verifier/verifier.wasm; then
        tail -40 "$work/verifier.log" >&2
        fail "dist/verifier/verifier.wasm is not built (above)"
    fi
    after_stamp="$(cat "$dir/.inputs.sha256" 2>/dev/null || echo none)"
    after_mtime="$(stat -c %Y "$dir/verifier.wasm" 2>/dev/null || echo none)"
    if [ "$before_stamp" != "$after_stamp" ] || [ "$before_mtime" != "$after_mtime" ]; then
        state=rebuilt
    fi
    printf 'module %s, sha256 %s; ' "$state" "$(sed -n 's/^sha256=//p' "$dir/manifest.txt")"
}

step_pins() {
    check_snapshot "during the run"
}

# Rebuilds the package and the checker, writes proofs/gate-expected.txt from the checker's report, then the statement pin.
update_statements() {
    local out="$proofs/statements.sha256" path
    if ! run_group "$work/build.log" "$proofs" 7200 lake build --wfail; then
        tail -40 "$work/build.log" >&2
        die "lake build --wfail failed: nothing was pinned"
    fi
    build_checker
    run_checker
    cp "$work/checker.report" "$proofs/gate-expected.txt"
    : >"$out.new"
    while IFS= read -r path; do
        if [ ! -f "$root/$path" ]; then
            rm -f "$out.new"
            die "cannot pin $path: the file does not exist"
        fi
        printf '%s  %s\n' "$(sha256sum "$root/$path" | cut -d' ' -f1)" "$path" >>"$out.new"
    done < <(statement_files)
    mv "$out.new" "$out"
    echo "proofs: wrote proofs/gate-expected.txt and proofs/statements.sha256 ($(wc -l <"$out") pinned files). The diffs of those two files are the sign-off of the pinned statements."
}

# One step: its name, its function, the time it took. The function prints its details and calls fail on error.
run_step() {
    local t0 t1
    STEP="$1"
    t0="$(date +%s)"
    printf 'proofs: %s ... ' "$STEP"
    "step_$STEP"
    t1="$(date +%s)"
    echo "ok ($((t1 - t0)) s)"
    STEP=""
}

cleanup() {
    rm -rf -- "$work"
}

main() {
    local only="" s update=0 t0 t1
    case "${1:-}" in
    "") ;;
    --only)
        [ "$#" -eq 2 ] || usage
        only="$2"
        for s in "${STEPS[@]}"; do
            [ "$s" = "$only" ] && break
        done
        [ "$s" = "$only" ] || usage
        ;;
    --update-statements)
        [ "$#" -eq 1 ] || usage
        update=1
        ;;
    *) usage ;;
    esac
    work="$(mktemp -d "${TMPDIR:-/tmp}/opencdr-proofs.XXXXXX")"
    trap cleanup EXIT
    trap 'echo FAIL; echo "proofs: ${STEP:-startup}: unexpected failure at line $LINENO" >&2; exit 1' ERR
    if [ "$update" -eq 1 ]; then
        update_statements
        return 0
    fi
    if [ -n "$only" ]; then
        run_step "$only"
        echo "proofs: partial run (--only $only): this is not a gate result; make proofs runs every step"
        return 0
    fi
    t0="$(date +%s)"
    for s in "${STEPS[@]}"; do
        run_step "$s"
    done
    t1="$(date +%s)"
    echo "proofs: all steps ok in $((t1 - t0)) s"
}

main "$@"
exit 0
