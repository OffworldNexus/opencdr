#!/usr/bin/env bash
# Gate behind `make cve`: validates the corpus manifests and curated rows, prints the
# coverage ledger and regenerates docs/testing/CVE-COVERAGE.md. Flags pass through
# (`make cve ARGS=--release`, `make cve ARGS=--check`, `make cve-links`).
set -euo pipefail
exec uv run --no-project scripts/cve_ledger.py "$@"
