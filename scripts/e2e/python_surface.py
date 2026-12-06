"""The Python surface of `make e2e-hosts`: one engine, every case of the manifest. Each manifest line is `name|input|tokens`
(tokens: `key=value`, with `--or` between alternatives, in the snake_case keys Python reads). The output bytes of a disarmed
case go to `<outdir>/<name>.bin`, and each case prints `=== <name>` and the conformance summary the Python extension
computes from the same outcome the public `Engine.disarm` maps.

Run as `uv run --project hosts/python python scripts/e2e/python_surface.py <manifest> <outdir>`.
"""

from __future__ import annotations

import sys
from pathlib import Path

from opencdr._native import Engine as NativeEngine


def settings_of(tokens: list[str]) -> list[dict[str, str]]:
    lists: list[list[tuple[str, str]]] = [[]]
    for token in tokens:
        if token == "--or":
            lists.append([])
            continue
        key, _, value = token.partition("=")
        lists[-1].append((key, value))
    return [dict(pairs) for pairs in lists]


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: python_surface.py <manifest> <outdir>", file=sys.stderr)
        return 2
    manifest, outdir = Path(argv[0]), Path(argv[1])
    engine = NativeEngine()
    for line in manifest.read_text().splitlines():
        if not line.strip():
            continue
        name, input_path, tokens = line.split("|", 2)
        record = engine.summarize(
            Path(input_path).read_bytes(), settings_of(tokens.split())
        )
        if record["bytes"]:
            (outdir / f"{name}.bin").write_bytes(record["bytes"])
        print(f"=== {name}")
        print(record["summary"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
