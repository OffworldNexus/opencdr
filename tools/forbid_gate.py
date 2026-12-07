"""The forbid gate of the TIFF writer (ADR-0002 decision 7; trust gate TC2 and TC3).

Checks the normal (non-dev, non-build) dependency tree of `opencdr-tiff-writer` for `wasm32-unknown-unknown`, and fails
when:

- any crate in the tree has a library root without `#![forbid(unsafe_code)]`;
- any crate in the tree has a build script or is a proc-macro (code that runs at build time on the host);
- `miniz_oxide` 0.9.1 or `adler2` 2.0.1 is missing, or is locked with a checksum other than the one TC2 pins.

The tree comes from `cargo tree --locked -p <package> -e normal`, which resolves the features of that package alone; the
targets and library roots come from `cargo metadata --locked`. Membership is never read from the whole workspace's
feature unification, which would count crates the writer does not build.

Usage: `uv run --no-project tools/forbid_gate.py [--manifest-path Cargo.toml] [--package opencdr-tiff-writer]`.
Exit status: 0 when the tree passes, 1 with one `forbid-gate: FAIL` line per violation, 2 when cargo cannot give the
tree or the lock file cannot be read. Run through `make forbid-gate`.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

TARGET = "wasm32-unknown-unknown"
DEFAULT_PACKAGE = "opencdr-tiff-writer"
# The two crates the writer's Deflate tree pins (TC2): version and `.crate` SHA-256 from the lock.
PINNED = {
    "miniz_oxide": (
        "0.9.1",
        "b63fbc4a50860e98e7b2aa7804ded1db5cbc3aff9193adaff57a6931bf7c4b4c",
    ),
    "adler2": (
        "2.0.1",
        "320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa",
    ),
}
FORBID = re.compile(r"^\s*#!\[forbid\(unsafe_code\)\]", re.MULTILINE)
LIBRARY_KINDS = {"lib", "rlib", "cdylib", "staticlib", "dylib"}

Key = tuple[str, str]


class GateError(Exception):
    """The gate cannot run: cargo refused, or a file it needs is missing."""


def cargo_tree(manifest: Path, package: str) -> list[Key]:
    """The (name, version) of every crate in the normal tree of `package` on the wasm32 target, from the lock."""
    command = [
        "cargo",
        "tree",
        "--locked",
        "--manifest-path",
        str(manifest),
        "-p",
        package,
        "-e",
        "normal",
        "--target",
        TARGET,
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise GateError(done.stderr.strip() or f"cargo tree failed for {package}")
    keys: list[Key] = []
    for line in done.stdout.splitlines():
        fields = line.split()
        if len(fields) < 2 or not fields[1].startswith("v"):
            continue
        key = (fields[0], fields[1][1:])
        if key not in keys:
            keys.append(key)
    if not keys:
        raise GateError(f"cargo tree printed no crates for {package}")
    return keys


def cargo_metadata(manifest: Path) -> dict[Key, dict]:
    """Every package of the lock, with its targets, keyed by name and version."""
    command = [
        "cargo",
        "metadata",
        "--locked",
        "--format-version",
        "1",
        "--manifest-path",
        str(manifest),
    ]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise GateError(done.stderr.strip() or "cargo metadata failed")
    return {
        (entry["name"], entry["version"]): entry
        for entry in json.loads(done.stdout)["packages"]
    }


def locked_checksums(lock: Path) -> dict[Key, str | None]:
    """The checksum of every package the lock file names, keyed by name and version."""
    try:
        data = tomllib.loads(lock.read_text(encoding="utf-8"))
    except OSError as error:
        raise GateError(f"cannot read {lock}: {error.strerror}") from error
    return {
        (package["name"], package["version"]): package.get("checksum")
        for package in data.get("package", [])
    }


def check_tree(
    index: dict[Key, dict],
    tree: list[Key],
    locked: dict[Key, str | None],
    pins: dict[str, tuple[str, str]],
) -> list[str]:
    """The violations of `tree`: forbid in every library root, no build script or proc-macro, and the pins."""
    problems: list[str] = []
    for key in tree:
        name, version = key
        label = f"{name} {version}"
        entry = index.get(key)
        if entry is None:
            problems.append(f"{label}: is not in the lock file's metadata")
            continue
        kinds = {kind for target in entry["targets"] for kind in target["kind"]}
        if "custom-build" in kinds:
            problems.append(f"{label}: has a build script, which runs on the host")
        if "proc-macro" in kinds:
            problems.append(f"{label}: is a proc-macro, which runs on the host")
        for target in entry["targets"]:
            if not LIBRARY_KINDS.intersection(target["kind"]):
                continue
            try:
                text = Path(target["src_path"]).read_text(encoding="utf-8")
            except OSError as error:
                problems.append(
                    f"{label}: cannot read its library root ({error.strerror})"
                )
                continue
            if not FORBID.search(text):
                problems.append(
                    f"{label}: its library root lacks #![forbid(unsafe_code)]"
                )
    names = {name: version for name, version in tree}
    for name, (version, digest) in pins.items():
        if name not in names:
            problems.append(f"{name} is not in the tree")
            continue
        if names[name] != version:
            problems.append(f"{name} is {names[name]}, the trust gate pins {version}")
        checksum = locked.get((name, version))
        if checksum != digest:
            problems.append(
                f"{name} {version} is locked with checksum {checksum}, the trust gate pins {digest}"
            )
    return problems


def main(argv: list[str] | None = None) -> int:
    """Runs the gate; returns the exit status."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--manifest-path", default="Cargo.toml")
    parser.add_argument("--package", default=DEFAULT_PACKAGE)
    args = parser.parse_args(argv)
    manifest = Path(args.manifest_path).resolve()
    try:
        tree = cargo_tree(manifest, args.package)
        index = cargo_metadata(manifest)
        locked = locked_checksums(manifest.parent / "Cargo.lock")
    except GateError as error:
        print(f"forbid-gate: {error}", file=sys.stderr)
        return 2
    problems = check_tree(index, tree, locked, PINNED)
    if problems:
        for problem in problems:
            print(f"forbid-gate: FAIL {problem}")
        return 1
    print(
        f"forbid-gate: PASS {args.package}: {len(tree)} crates on {TARGET}, every library root "
        "forbids unsafe code, no build script or proc-macro, miniz_oxide 0.9.1 and adler2 2.0.1 locked as TC2"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
