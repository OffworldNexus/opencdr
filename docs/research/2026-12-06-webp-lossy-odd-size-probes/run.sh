#!/usr/bin/env bash
# Runs the webp-lossy odd-size probes. Usage: bash run.sh <dir-of-release-bins> <empty-scratch-dir>
# The scratch directory receives the generated .webp files (they are inputs made by this probe, not corpus files).
set -euo pipefail
B="$1"
T="$2"
mkdir -p "$T"
echo "## decoder 1: image-webp 0.2.5 (columns: bytes, decoded size and channels, max per-channel error by region)"
"$B/odd_edge" --write "$T"
echo "## decoder 2: libwebp via Pillow (same regions; mode is what libwebp produced)"
uv run --no-project "$(dirname "$0")/libwebp_edge.py" "$T"
