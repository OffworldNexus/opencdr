#!/usr/bin/env bash
# Gate behind `make budgets` and `make budgets-check`. Both run the real PNG ladder (about six minutes in release).
#   budgets        measure the ladder, fit the constants (scripts/budgets_fit.py) and write
#                  crates/opencdr-policy/src/resource/png_measured.rs, then prove that file compiles.
#   budgets --check (`make budgets-check`) measure the ladder and verify the committed constants row by row against the
#                  contract (no Python, no network, no scipy).
set -euo pipefail

example=(cargo run --release --locked -p opencdr-host --features testkit --example measure_png)

if [ "${1:-}" = "--check" ]; then
    exec "${example[@]}" -- --check
fi
if [ $# -gt 0 ]; then
    echo "usage: scripts/budgets.sh [--check]" >&2
    exit 2
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
measurement="$tmp/measurements.jsonl"

"${example[@]}" >"$measurement"
if [ "$(grep -c '"case"' "$measurement")" -eq 0 ]; then
    echo "budgets: the ladder ran zero rows" >&2
    exit 1
fi

uv run --no-project scripts/budgets_fit.py "$measurement"
cargo build --locked -p opencdr-policy
echo "budgets: review the constants with: git diff -- crates/opencdr-policy/src/resource/png_measured.rs"
