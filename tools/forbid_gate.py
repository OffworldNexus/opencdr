"""The forbid gate of the encoder packages (ADR-0002 decision 7; the TIFF writer's trust gates TC2 and TC3; the JPEG encoder's
gate C16).

`make forbid-gate` runs it once per gated package (GATES). For each one it reads the normal dependency tree of the package
for wasm32-unknown-unknown, with the features the package builds with, and fails when:

- a crate in the tree has a library root that does not forbid unsafe code. A root passes when it has
  `#![forbid(unsafe_code)]`, or `#![cfg_attr(not(feature = "simd"), forbid(unsafe_code))]` while `simd` is not resolved for
  that crate. A guest crate listed in DENY_ROOT_SITES may instead deny unsafe code, when the only files under its `src/` that
  allow it are the files the table names;
- a crate has a build script or is a proc-macro (code that runs on the host at build time);
- a pinned crate (the package's PINS) is missing, is another version, or is locked with another `.crate` checksum;
- a crate the package names as bare (jpeg-encoder) resolves any feature (std and simd both off);
- the row has an allow-list (tools/encoder_trees/<row>.txt) and the normalised `cargo tree` of the row, with the features each
  crate resolves, differs from it in any line or in its order. Two rows of opencdr-guest-jpeg are allow-listed: the encoder
  tree (`opencdr-guest-jpeg`) and the decoder tree (`opencdr-guest-jpeg-decoder`, `--features decoder`). The decoder's C
  archive is linked by the build, not by cargo, so its tree is workspace crates only and names no third-party pin.
- the carve-out files of DENY_ROOT_SITES (the wasm entries, the SDK's FFI and the decoder's ffi.rs) are the only files that
  allow unsafe code: any other file of a deny-rooted guest that allows it fails.

A package the gate does not know fails closed: exit 2, never a pass.

NOT checked here (C16, open): the artefact symbol check, that the built wasm module contains no SIMD or atomic code and imports
only `opencdr.read` and `opencdr.write`. The `.crate` contents are not re-hashed: the checksums are the lock file's.

Usage: `uv run --no-project tools/forbid_gate.py --package <name> [--manifest-path Cargo.toml]`, and
`... --package <name> --write-allowlist` to regenerate the package's allow-list after a reviewed change to its tree.
Exit status: 0 when every check passes; 1 with one `forbid-gate: FAIL` line per violation; 2 when the gate cannot run (cargo,
the lock file, an allow-list file, or an unknown package).
"""

from __future__ import annotations

import argparse
import difflib
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

TARGET = "wasm32-unknown-unknown"
DEFAULT_PACKAGE = "opencdr-tiff-writer"
ALLOWLIST_DIR = Path(__file__).resolve().parent / "encoder_trees"

# The pins of the encoders: name -> (version, `.crate` SHA-256 from the lock).
PINS_TIFF = {
    "miniz_oxide": (
        "0.9.1",
        "b63fbc4a50860e98e7b2aa7804ded1db5cbc3aff9193adaff57a6931bf7c4b4c",
    ),
    "adler2": (
        "2.0.1",
        "320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa",
    ),
}
PINS_JPEG = {
    "jpeg-encoder": (
        "0.7.1",
        "a0370574b86f7eca156b9f298392b5e69a23f8c86f3f865add60bbc2e79467a6",
    ),
}

FORBID = re.compile(r"^\s*#!\[forbid\(unsafe_code\)\]", re.MULTILINE)
FORBID_UNLESS_SIMD = re.compile(
    r'^\s*#!\[cfg_attr\(not\(feature = "simd"\), forbid\(unsafe_code\)\)\]',
    re.MULTILINE,
)
DENY = re.compile(r"^\s*#!\[deny\(unsafe_code\)\]", re.MULTILINE)
ALLOW_UNSAFE = "allow(unsafe_code)"
LIBRARY_KINDS = {"lib", "rlib", "cdylib", "staticlib", "dylib"}
# The guest crates whose root denies unsafe code, with the files under their `src/` that may allow it: the wasm entries
# (entry.rs), the SDK's FFI (opencdr-guest's ffi.rs), and the JPEG decoder's one carve-out (decode/ffi.rs: the C allocator,
# the read callback and the shim's declarations; docs/design/images-ir.md section 4.3). Any other file that allows it fails.
DENY_ROOT_SITES: dict[str, frozenset[str]] = {
    "opencdr-guest": frozenset({"src/ffi.rs"}),
    "opencdr-guest-jpeg": frozenset({"src/entry.rs", "src/decode/ffi.rs"}),
}
# The path `cargo tree` prints after a workspace crate's version; removed so an allow-list holds in any checkout.
PATH_SUFFIX = re.compile(r" \([^()]*\)")
ALLOWLIST_HEADER = (
    "# The expected normalised `cargo tree` of the package: one line per crate, in tree order, with the features it resolves.",
    "# Command: cargo tree --locked --target wasm32-unknown-unknown -e normal -p {package} {args}",
    "#          --prefix none --format '{{p}} [{{f}}]', with each workspace crate's path removed.",
    "# Regenerate after a reviewed change: uv run --no-project tools/forbid_gate.py --package {row} --write-allowlist",
    "# `make forbid-gate` fails on any difference from this file.",
)

Key = tuple[str, str]


class GateError(Exception):
    """The gate cannot run: cargo refused, or a file it needs is missing."""


@dataclass(frozen=True)
class Gate:
    """What the gate checks for one encoder package."""

    pins: dict[str, tuple[str, str]]
    cargo_args: tuple[str, ...] = ()
    bare: frozenset[str] = frozenset()
    allowlist: str | None = None
    # The cargo package the row checks, when the row's name is a role of it (the decoder row below).
    package: str | None = None


# The keys are the names `--package` takes. A row whose key is a role of a package names the package in `package`.
GATES: dict[str, Gate] = {
    "opencdr-tiff-writer": Gate(pins=PINS_TIFF),
    "opencdr-jpeg-writer": Gate(pins=PINS_JPEG, bare=frozenset({"jpeg-encoder"})),
    # The shipped encoder module is built from this guest with `--no-default-features --features encoder` (scripts/wasm.sh).
    "opencdr-guest-jpeg": Gate(
        pins=PINS_JPEG,
        cargo_args=("--no-default-features", "--features", "encoder"),
        bare=frozenset({"jpeg-encoder"}),
        allowlist="opencdr-guest-jpeg.txt",
    ),
    # The decoder module of the same guest (`--features decoder`, scripts/wasm.sh). Its tree is workspace crates only: the
    # libjpeg archive is linked by the build, not a cargo dependency, so no third-party crate is pinned or allow-listed.
    "opencdr-guest-jpeg-decoder": Gate(
        package="opencdr-guest-jpeg",
        pins={},
        cargo_args=("--no-default-features", "--features", "decoder"),
        allowlist="opencdr-guest-jpeg-decoder.txt",
    ),
}


def tree_lines(
    manifest: Path, package: str, cargo_args: tuple[str, ...] = ()
) -> list[str]:
    """The normalised `cargo tree` of `package` on the wasm32 target: one `name version [features]` line per node."""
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
        "{p} [{f}]",
        *cargo_args,
    ]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise GateError(done.stderr.strip() or f"cargo tree failed for {package}")
    lines = [
        PATH_SUFFIX.sub("", line).strip()
        for line in done.stdout.splitlines()
        if line.strip()
    ]
    if not lines:
        raise GateError(f"cargo tree printed no crates for {package}")
    return lines


def parse_tree(lines: list[str]) -> tuple[list[Key], dict[Key, set[str]]]:
    """The (name, version) of every crate in the tree, in tree order, and the features each crate resolves."""
    keys: list[Key] = []
    features: dict[Key, set[str]] = {}
    for line in lines:
        fields = line.split()
        if len(fields) < 2 or not fields[1].startswith("v"):
            continue
        key = (fields[0], fields[1][1:])
        if key not in keys:
            keys.append(key)
        listed = line[line.rfind("[") + 1 : line.rfind("]")] if "[" in line else ""
        features.setdefault(key, set()).update(
            name.strip() for name in listed.split(",") if name.strip()
        )
    if not keys:
        raise GateError("cargo tree printed no crate line")
    return keys, features


def cargo_tree_features(
    manifest: Path, package: str, cargo_args: tuple[str, ...] = ()
) -> tuple[list[Key], dict[Key, set[str]]]:
    """The crates of `package`'s wasm32 tree and the features each resolves."""
    return parse_tree(tree_lines(manifest, package, cargo_args))


def cargo_tree(manifest: Path, package: str) -> list[Key]:
    """The (name, version) of every crate in the normal tree of `package` on the wasm32 target, from the lock."""
    return cargo_tree_features(manifest, package)[0]


def cargo_metadata(manifest: Path) -> dict[Key, dict]:
    """Every package of the lock, with its targets and manifest path, keyed by name and version."""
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


def unsafe_site_problems(name: str, crate_dir: Path) -> list[str]:
    """The files under `src/` that allow unsafe code, compared with the sites DENY_ROOT_SITES names for `name`."""
    allowed = DENY_ROOT_SITES[name]
    found: set[str] = set()
    for path in sorted((crate_dir / "src").rglob("*.rs")):
        if ALLOW_UNSAFE in path.read_text(encoding="utf-8"):
            found.add(path.relative_to(crate_dir).as_posix())
    problems = [
        f"{site} allows unsafe code, and it is not an allowed unsafe site"
        for site in sorted(found - allowed)
    ]
    problems.extend(
        f"{site} is an allowed unsafe site but does not allow unsafe code"
        for site in sorted(allowed - found)
    )
    return problems


def root_problems(
    text: str, features: set[str], name: str, crate_dir: Path
) -> list[str]:
    """The violations of one library root's unsafe-code attribute."""
    if FORBID.search(text):
        return []
    if FORBID_UNLESS_SIMD.search(text):
        if "simd" in features:
            return ["its library root lacks #![forbid(unsafe_code)] (simd is resolved)"]
        return []
    if DENY.search(text) and name in DENY_ROOT_SITES:
        return unsafe_site_problems(name, crate_dir)
    return ["its library root lacks #![forbid(unsafe_code)]"]


def check_tree(
    index: dict[Key, dict],
    tree: list[Key],
    locked: dict[Key, str | None],
    pins: dict[str, tuple[str, str]],
    features: dict[Key, set[str]] | None = None,
    bare: frozenset[str] = frozenset(),
) -> list[str]:
    """The violations of `tree`: the library roots, build scripts and proc-macros, the pins, and the bare crates' features."""
    resolved = features or {}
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
        crate_dir = Path(entry["manifest_path"]).parent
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
            problems.extend(
                f"{label}: {problem}"
                for problem in root_problems(
                    text, resolved.get(key, set()), name, crate_dir
                )
            )
    names = {name: version for name, version in tree}
    for name, (version, digest) in pins.items():
        if name not in names:
            problems.append(f"{name} is not in the tree")
            continue
        if names[name] != version:
            problems.append(f"{name} is {names[name]}, the gate pins {version}")
        checksum = locked.get((name, version))
        if checksum != digest:
            problems.append(
                f"{name} {version} is locked with checksum {checksum}, the gate pins {digest}"
            )
    for name in sorted(bare):
        if name not in names:
            problems.append(f"{name} is not in the tree")
            continue
        features_of = sorted(
            {
                feature
                for key, found in resolved.items()
                if key[0] == name
                for feature in found
            }
        )
        if features_of:
            problems.append(
                f"{name} resolves features {features_of}; it must resolve none (std and simd off)"
            )
    return problems


def read_allowlist(path: Path) -> list[str]:
    """The expected tree lines of an allow-list file: comments and blank lines are skipped."""
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as error:
        raise GateError(
            f"cannot read the allow-list {path}: {error.strerror}"
        ) from error
    return [
        line.strip()
        for line in text.splitlines()
        if line.strip() and not line.startswith("#")
    ]


def allowlist_problems(actual: list[str], expected: list[str], name: str) -> list[str]:
    """One violation per line that differs between the tree and its allow-list, in either direction."""
    if actual == expected:
        return []
    diff = difflib.unified_diff(
        expected, actual, "allow-list", "cargo tree", lineterm="", n=0
    )
    return [
        f"the tree differs from {name}: {line[:1]} {line[1:]}"
        for line in diff
        if line[:1] in ("+", "-") and not line.startswith(("+++", "---"))
    ]


def main(argv: list[str] | None = None) -> int:
    """Runs the gate for one package; returns the exit status."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--manifest-path", default="Cargo.toml")
    parser.add_argument("--package", default=DEFAULT_PACKAGE)
    parser.add_argument(
        "--write-allowlist",
        action="store_true",
        help="write the package's allow-list from its current tree instead of checking it",
    )
    args = parser.parse_args(argv)
    gate = GATES.get(args.package)
    if gate is None:
        print(
            f"forbid-gate: FAIL unknown package {args.package}: the gate knows "
            f"{', '.join(sorted(GATES))}, and refuses any other package rather than pass it"
        )
        return 2
    manifest = Path(args.manifest_path).resolve()
    allow_path = ALLOWLIST_DIR / gate.allowlist if gate.allowlist else None
    package = gate.package or args.package
    try:
        lines = tree_lines(manifest, package, gate.cargo_args)
        tree, features = parse_tree(lines)
        index = cargo_metadata(manifest)
        locked = locked_checksums(manifest.parent / "Cargo.lock")
    except GateError as error:
        print(f"forbid-gate: {error}", file=sys.stderr)
        return 2
    if args.write_allowlist:
        if allow_path is None:
            print(f"forbid-gate: FAIL {args.package} has no allow-list to write")
            return 2
        header = [
            line.format(
                package=package, row=args.package, args=" ".join(gate.cargo_args)
            )
            for line in ALLOWLIST_HEADER
        ]
        allow_path.write_text("\n".join(header + lines) + "\n", encoding="utf-8")
        print(f"forbid-gate: wrote {allow_path} ({len(lines)} lines)")
        return 0
    problems = check_tree(index, tree, locked, gate.pins, features, gate.bare)
    if allow_path is not None:
        try:
            expected = read_allowlist(allow_path)
        except GateError as error:
            print(f"forbid-gate: {error}", file=sys.stderr)
            return 2
        problems.extend(allowlist_problems(lines, expected, allow_path.name))
    if problems:
        for problem in problems:
            print(f"forbid-gate: FAIL {args.package}: {problem}")
        return 1
    print(
        f"forbid-gate: PASS {args.package}: {len(tree)} crates on {TARGET}; every library root forbids unsafe code "
        "(or names its allowed sites), no build script or proc-macro, the pins hold"
        + (", the bare crates resolve no feature" if gate.bare else "")
        + (", the tree matches its allow-list" if allow_path is not None else "")
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
