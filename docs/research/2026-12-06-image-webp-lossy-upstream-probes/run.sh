#!/usr/bin/env bash
# Runs every case of the image-webp 0.2.5 probes. Usage:
#   bash run.sh <dir-of-default-release-bins> <dir-of-overflow-checked-release-bins>
# Panics print to stderr; both streams are shown. Each line is one run; "exit=N" is its exit code.
set -uo pipefail
B="$1"
O="$2"
# Prints the binary name (not its directory) and redacts the cargo registry prefix from panic lines.
run() {
    echo "== $(basename "$1") ${*:2}"
    "$@" 2>&1 | sed "s#$HOME/.cargo/registry/src/[^/]*/#~/.cargo/registry/src/*/#g"
    echo "exit=${PIPESTATUS[0]}"
}

echo "## default release profile (overflow checks off)"
for w in 16383 16384 16385 20000 65521 65535; do run "$B/d1_width" "$w"; done
run "$B/d1r_rgba" 16384
run "$B/d1r_rgba" 16385
for q in 100 101 255; do run "$B/d2_quality" "$q"; done
run "$B/d3_buffer_len" lossy 48
run "$B/d3_buffer_len" lossy 47
run "$B/d3_buffer_len" lossless 48
run "$B/d3_buffer_len" lossless 47
for wh in "16 16" "17 17" "33 17" "16 17" "17 16" "1 2"; do run "$B/d5_odd_edge" $wh; done

echo "## overflow checks on"
for w in 65520 65521 65535; do run "$O/d1_width" "$w"; done
