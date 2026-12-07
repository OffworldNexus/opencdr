#!/usr/bin/env bash
# Gate behind `make budgets` and `make budgets-check`. Both keep the committed constants and reference pages in step with
# the model.
#   budgets          measure the PNG ladder, fit the constants (scripts/budgets_fit.py), write png_measured.rs, then check
#                    the freshly compiled constants row by row (measure_png --check, which measures the ladder again), and
#                    only then regenerate docs/reference/resources.md and resources-model.md from their templates.
#   budgets --check  first diff both pages rendered from the committed constants against the committed pages (seconds),
#                    then measure the ladder and verify every row against the contract (about six minutes).
set -euo pipefail

pages=(docs/reference/resources.md docs/reference/resources-model.md)
templates=(scripts/resources/page.md.tmpl scripts/resources/model.md.tmpl)
measure=(cargo run --release --locked -p opencdr-host --features testkit --example measure_png)
render=(cargo run -q --locked -p opencdr-docgen --bin resources_page --)

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# render_pages DIR: every page rendered from its template into DIR, under the page's own file name.
render_pages() {
    for i in "${!pages[@]}"; do
        "${render[@]}" "${templates[i]}" >"$1/$(basename "${pages[i]}")"
    done
}

if [ "${1:-}" = "--check" ]; then
    render_pages "$tmp"
    for i in "${!pages[@]}"; do
        if ! diff -u "${pages[i]}" "$tmp/$(basename "${pages[i]}")"; then
            echo "budgets: ${pages[i]} is stale for the committed constants: run make budgets" >&2
            exit 1
        fi
    done
    exec "${measure[@]}" -- --check
fi
if [ $# -gt 0 ]; then
    echo "usage: scripts/budgets.sh [--check]" >&2
    exit 2
fi

"${measure[@]}" >"$tmp/measurements.jsonl"
if [ "$(grep -c '"case"' "$tmp/measurements.jsonl")" -eq 0 ]; then
    echo "budgets: the ladder ran zero rows" >&2
    exit 1
fi
uv run --no-project scripts/budgets_fit.py "$tmp/measurements.jsonl"
rustfmt --edition 2024 crates/opencdr-policy/src/resource/png_measured.rs
# The fresh constants are compiled in by this run: measure the ladder again and check every row against the contract.
"${measure[@]}" -- --check
render_pages "$tmp"
for i in "${!pages[@]}"; do
    cp "$tmp/$(basename "${pages[i]}")" "${pages[i]}"
done
echo "budgets: review with: git diff -- crates/opencdr-policy/src/resource/png_measured.rs ${pages[*]}"
