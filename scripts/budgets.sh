#!/usr/bin/env bash
# Gate behind `make budgets` and `make budgets-check`. Both keep the committed reference pages in step with the model.
#   budgets          measure the PNG ladder, fit the constants (scripts/budgets_fit.py), write png_measured.rs, then
#                    regenerate docs/reference/resources.md and resources-model.md from their templates.
#   budgets --check  first diff both pages rendered from the committed constants against the committed pages (seconds),
#                    then measure the ladder and verify every row against the contract (about six minutes).
set -euo pipefail

pages=(docs/reference/resources.md docs/reference/resources-model.md)
templates=(scripts/resources/page.md.tmpl scripts/resources/model.md.tmpl)
example=(cargo run --release --locked -p opencdr-host --features testkit --example measure_png)

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# render_pages DIR: every page rendered from its template into DIR, under the page's own file name.
render_pages() {
    for i in "${!pages[@]}"; do
        cargo run -q --locked -p opencdr-policy --example resources_page -- "${templates[i]}" \
            >"$1/$(basename "${pages[i]}")"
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
    exec "${example[@]}" -- --check
fi
if [ $# -gt 0 ]; then
    echo "usage: scripts/budgets.sh [--check]" >&2
    exit 2
fi

"${example[@]}" >"$tmp/measurements.jsonl"
if [ "$(grep -c '"case"' "$tmp/measurements.jsonl")" -eq 0 ]; then
    echo "budgets: the ladder ran zero rows" >&2
    exit 1
fi
uv run --no-project scripts/budgets_fit.py "$tmp/measurements.jsonl"
cargo build --locked -q -p opencdr-policy
render_pages "$tmp"
for i in "${!pages[@]}"; do
    cp "$tmp/$(basename "${pages[i]}")" "${pages[i]}"
done
echo "budgets: review with: git diff -- crates/opencdr-policy/src/resource/png_measured.rs ${pages[*]}"
