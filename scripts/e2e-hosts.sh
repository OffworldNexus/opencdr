#!/usr/bin/env bash
# `make e2e-hosts`: the CLI, the Rust crate, the Python package and the Node package disarm the same files under the same
# policies, one process per surface for all the cases. Each case has an expected outcome (a disarm, or a rejection code,
# or a usage error); the CLI must produce it, and every library must agree with the CLI: the same output bytes for a
# disarm, the same rendered rejection or usage message otherwise, and the same header (code, key, limit) on every surface.
# Four comparisons are counted per case; the gate fails unless the count is exactly four per case, and on any difference.
set -euo pipefail
cd "$(dirname "$0")/.."

started=$(date +%s)

need() {
  if ! command -v "$1" > /dev/null 2>&1; then
    echo "e2e-hosts: '$1' is not on PATH: install it, then re-run make e2e-hosts" >&2
    exit 1
  fi
}
for tool in cargo uv node bash sha256sum; do need "$tool"; done

target=${CARGO_TARGET_DIR:-target}
out=dist/e2e
rm -rf "$out"
mkdir -p "$out/cli" "$out/rust" "$out/python" "$out/node"
inputs=dist/fixtures

# The builds: the shipped profile (host) for every surface, so the bindings are the ones a user installs.
cargo build --locked --profile host -p opencdr-cli
cargo build --locked --profile host -p opencdr --example e2e_surface
bash scripts/node-addon.sh host > /dev/null
MATURIN_PEP517_ARGS="--profile host" uv run --project hosts/python --reinstall-package opencdr python -c 'import opencdr' > /dev/null
uv run --no-project scripts/e2e/inputs.py "$inputs" > /dev/null

CLI="$target/host/opencdr"
RUST="$target/host/examples/e2e_surface"

# name | expected outcome | input | policy tokens (snake_case keys; --or between alternatives)
cases=(
  "gray8|disarmed|$inputs/gray8.png|kind=image output_format=png"
  "default-output|disarmed|$inputs/gray8.png|kind=image"
  "webp-quality-30|disarmed|$inputs/gray8.png|kind=image output_format=webp quality=30"
  "webp-lossless|disarmed|$inputs/gray8.png|kind=image output_format=webp lossless=true"
  "webp-rgba-alpha|disarmed|$inputs/rgba8.png|kind=image output_format=webp"
  "webp-odd-size|disarmed|$inputs/odd.png|kind=image output_format=webp"
  "rgba16|disarmed|$inputs/rgba16.png|kind=image output_format=png"
  "photo-fit|disarmed|$inputs/big.png|kind=image output_format=png max_dimensions=2048x2048"
  "reject-oversize|dimensions-exceeded|$inputs/gray8.png|kind=image output_format=png max_dimensions=8x8 oversize=reject"
  "list-second|disarmed|$inputs/gray8.png|kind=image output_format=png max_dimensions=8x8 oversize=reject name=tiny --or kind=image output_format=png name=wide"
  "list-refused|no-alternative-accepted|$inputs/gray8.png|kind=image output_format=png max_dimensions=8x8 oversize=reject name=a --or kind=image output_format=png max_dimensions=4x4 oversize=reject name=b"
  "hostile-truncated|malformed-input|$inputs/truncated.png|kind=image output_format=png"
  "hostile-heic|unsupported-format|$inputs/photo.heic|kind=image output_format=png"
  "hostile-empty|unknown-format|$inputs/empty.bin|kind=image output_format=png"
  "hostile-apng|animation-not-allowed|$inputs/anim.png|kind=image output_format=png"
  "hostile-iccp|unsupported-color|$inputs/iccp.png|kind=image output_format=png"
  "usage-quality|usage|$inputs/gray8.png|kind=image output_format=png quality=80"
)

# The manifest every surface reads: name|absolute input|tokens.
manifest="$out/manifest.txt"
: > "$manifest"
for entry in "${cases[@]}"; do
  IFS='|' read -r name expect input tokens <<< "$entry"
  printf '%s|%s|%s\n' "$name" "$PWD/$input" "$tokens" >> "$manifest"
done

# Each surface, one process for every case. Its output is split into one file per case.
"$RUST" "$manifest" "$out/rust" > "$out/rust.all"
uv run --project hosts/python python scripts/e2e/python_surface.py "$manifest" "$out/python" > "$out/python.all"
node scripts/e2e/node_surface.mjs "$manifest" "$out/node" > "$out/node.all"
for surface in rust python node; do
  for entry in "${cases[@]}"; do
    IFS='|' read -r name _ _ _ <<< "$entry"
    : > "$out/$surface/$name.txt"
  done
  awk -v dir="$out/$surface" '/^=== /{ file = dir "/" $2 ".txt"; next } { if (file != "") print >> file }' "$out/$surface.all"
done

# The CLI, one process per case, and the checks.
flags_for() {
  local token key value
  for token in "$@"; do
    if [[ $token == --or ]]; then
      printf '%s\n' --or
    else
      key=${token%%=*}
      value=${token#*=}
      printf '%s\n' "--${key//_/-}" "$value"
    fi
  done
}

# The text of a surface after its header line (the render or the message), and the CLI's from the error line on.
body() { tail -n +2 "$1"; }
cli_body() { sed -n '/^error\[/,$p' "$1"; }
header() { head -n 1 "$1" | cut -d' ' -f1; }

compared=0
failed=()
printf '%-18s %-30s %-6s %-6s %-6s %-6s\n' CASE EXPECTED CLI RUST PYTHON NODE

for entry in "${cases[@]}"; do
  IFS='|' read -r name expect input tokens <<< "$entry"
  read -r -a toks <<< "$tokens"
  mapfile -t flags < <(flags_for "${toks[@]}")
  cli_status=0
  "$CLI" disarm "$input" -o "$out/cli/$name.bin" "${flags[@]}" > "$out/cli/$name.out" 2> "$out/cli/$name.err" || cli_status=$?
  cli_err="$out/cli/$name.err"
  cli_sha=""
  if [[ $cli_status == 0 ]]; then cli_sha=$(sha256sum "$out/cli/$name.bin" | cut -d' ' -f1); fi
  # A case with no output_format writes this build's default output, which is WebP (DX-1): its bytes must say so.
  if [[ $name == default-output && $cli_status == 0 ]] && { [[ "$(head -c 4 "$out/cli/$name.bin")" != RIFF ]] || [[ "$(head -c 12 "$out/cli/$name.bin" | tail -c 4)" != WEBP ]]; }; then
    failed+=("$name: the default output is not WebP")
  fi

  # 1. The CLI produces the expected outcome.
  cli_ok=DIFF
  if [[ $expect == disarmed ]]; then
    [[ $cli_status == 0 ]] && cli_ok=same
  elif [[ $expect == usage ]]; then
    [[ $cli_status == 2 ]] && grep -q '^error\[usage\]:' "$cli_err" && cli_ok=same
  else
    [[ $cli_status == 3 ]] && grep -q "^error\[$expect\]:" "$cli_err" && cli_ok=same
  fi
  [[ $cli_ok == same ]] || failed+=("$name: the CLI did not produce '$expect' (exit $cli_status)")
  compared=$((compared + 1))

  # 2-4. Each library agrees with the CLI: same header (structured fields), same bytes or same rendered text.
  row_cells=()
  for surface in rust python node; do
    file="$out/$surface/$name.txt"
    verdict=DIFF
    # The whole header line (the structured fields: code, key, limit, matched) must equal Rust's on every surface.
    same_header=no
    if [[ "$(head -n 1 "$file")" == "$(head -n 1 "$out/rust/$name.txt")" ]]; then same_header=yes; fi
    if [[ $same_header == yes ]]; then
      if [[ $expect == disarmed ]]; then
        if [[ $(header "$file") == disarmed && -f "$out/$surface/$name.bin" && \
              "$(sha256sum "$out/$surface/$name.bin" | cut -d' ' -f1)" == "$cli_sha" ]]; then
          verdict=same
        fi
      else
        want=rejected
        if [[ $expect == usage ]]; then want=usage; fi
        if [[ $(header "$file") == "$want" && "$(body "$file")" == "$(cli_body "$cli_err")" ]]; then
          verdict=same
        fi
      fi
    fi
    [[ $verdict == same ]] || failed+=("$name: $surface disagrees with the CLI")
    compared=$((compared + 1))
    row_cells+=("$verdict")
  done
  printf '%-18s %-30s %-6s %-6s %-6s %-6s\n' "$name" "$expect" "$cli_ok" "${row_cells[@]}"
done

expected_count=$(( ${#cases[@]} * 4 ))
echo
echo "e2e-hosts: $compared comparisons over ${#cases[@]} cases (expected $expected_count) in $(( $(date +%s) - started )) s"
if [[ $compared -ne $expected_count ]]; then
  echo "e2e-hosts: FAILED: $compared comparisons ran, $expected_count were expected" >&2
  exit 1
fi
if [[ ${#failed[@]} -gt 0 ]]; then
  printf 'e2e-hosts: FAILED, %d difference(s):\n' "${#failed[@]}" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
echo "e2e-hosts: every surface agrees with the CLI: identical output bytes, identical rejections and usage messages"
