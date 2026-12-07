#!/usr/bin/env bash
# The mutation gate of the Rust reference verifier (`make mutants-verifier`; docs/design/ir-reference-verifier.md).
#
# Reads the outcomes of the cargo-mutants run in `mutants.out/outcomes.json`. A mutant counts as killed when it is
# caught or times out (a hung mutant is a detected change; this is the rule), so:
#   killed = (caught + timeout) / (caught + timeout + missed)
# Unviable mutants are reported and left out of the ratio. The gate fails under 85 % killed, when the outcomes file is
# missing (the run did not finish), when no mutant ran, and when cargo-mutants exits with a code other than 0, 2 or 3:
# 0 is "all caught or unviable", 2 is "some missed", 3 is "some timed out"; any other code is an error of the run.
#
# Usage: bash scripts/mutants-gate.sh [cargo-mutants exit status]
set -euo pipefail

status="${1:-unknown}"
outcomes="mutants.out/outcomes.json"
threshold=85

case "$status" in
	0 | 2 | 3) ;;
	*)
		echo "mutants-gate: FAIL: cargo-mutants exited $status (0, 2 and 3 are the only run results the gate judges)" >&2
		exit 1
		;;
esac

if [ ! -f "$outcomes" ]; then
	echo "mutants-gate: $outcomes is missing (cargo-mutants exit $status): the run did not finish" >&2
	exit 1
fi

uv run --no-project python - "$outcomes" "$threshold" "$status" <<'PY'
import collections
import json
import sys

path, threshold, status = sys.argv[1], int(sys.argv[2]), sys.argv[3]
with open(path, encoding="utf-8") as handle:
    entries = json.load(handle).get("outcomes", [])

counts = collections.Counter()
survivors = []
for entry in entries:
    scenario = entry.get("scenario")
    if not isinstance(scenario, dict) or "Mutant" not in scenario:
        continue  # the baseline run is not a mutant
    summary = entry.get("summary", "")
    counts[summary] += 1
    if summary == "MissedMutant":
        survivors.append(scenario["Mutant"].get("name", "<unnamed mutant>"))

caught = counts["CaughtMutant"]
missed = counts["MissedMutant"]
timeout = counts["Timeout"]
unviable = counts["Unviable"]
ran = caught + missed + timeout + unviable

print(
    f"mutants-gate: cargo-mutants exit {status}; mutants {ran}: caught {caught}, "
    f"timeout {timeout} (counted as killed), missed {missed}, unviable {unviable}"
)
if ran == 0:
    print("mutants-gate: FAIL: no mutant ran", file=sys.stderr)
    sys.exit(1)
if caught + timeout + missed == 0:
    print("mutants-gate: FAIL: every mutant is unviable", file=sys.stderr)
    sys.exit(1)

killed = 100 * (caught + timeout) / (caught + timeout + missed)
print(f"mutants-gate: killed {killed:.1f} % (threshold {threshold} %)")
for name in survivors:
    print(f"mutants-gate: survivor: {name}")
if killed < threshold:
    print(f"mutants-gate: FAIL: {killed:.1f} % killed is under {threshold} %", file=sys.stderr)
    sys.exit(1)
print("mutants-gate: PASS")
PY
