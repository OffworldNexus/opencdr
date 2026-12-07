"""The forbid gate of the in-house encoders (ADR-0002 decision 7; the TIFF trust gate TC2 and TC3; the WebP trust gate).

Checks the normal (non-dev, non-build) dependency tree of one writer crate for `wasm32-unknown-unknown`, and fails when:

- any crate in the tree has a library root without `#![forbid(unsafe_code)]`, unless it is an exempt crate at its pinned
  version whose sources contain no `unsafe` token at all (checked here, not assumed);
- any crate in the tree has a build script or is a proc-macro (code that runs at build time on the host);
- a pinned crate of the writer is missing, or is locked with a version or a checksum other than the one the trust gate pins;
- a feature the trust gate turns off is on in the tree (the WebP writer's `webp-lossy` `simd` and `vp8l`).

The tree comes from `cargo tree --locked -p <package> -e normal`, which resolves the features of that package alone; the
features come from `cargo tree --locked -p <package> -e normal,features`; the targets and library roots come from
`cargo metadata --locked`. Membership is never read from the whole workspace's feature unification, which would count
crates the writer does not build.

Usage: `uv run --no-project tools/forbid_gate.py [--manifest-path Cargo.toml] [--package opencdr-tiff-writer]`.
Exit status: 0 when the tree passes, 1 with one `forbid-gate: FAIL` line per violation, 2 when the package has no policy,
cargo cannot give the tree, or the lock file cannot be read. Run through `make forbid-gate`, once per writer package.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

TARGET = "wasm32-unknown-unknown"
DEFAULT_PACKAGE = "opencdr-tiff-writer"
FORBID = re.compile(r"^\s*#!\[forbid\(unsafe_code\)\]", re.MULTILINE)
UNSAFE_TOKEN = re.compile(r"\bunsafe\b")
FEATURE_LINE = re.compile(r'^(\S+) feature "([^"]+)"')
LIBRARY_KINDS = {"lib", "rlib", "cdylib", "staticlib", "dylib"}
Key = tuple[str, str]


class GateError(Exception):
    """The gate cannot run: cargo refused, or a file it needs is missing."""


@dataclass(frozen=True)
class Policy:
    """What one writer's tree must hold: the pinned crates (version and `.crate` SHA-256), the features it turns off, and
    the crates whose library root may lack `#![forbid(unsafe_code)]` at one pinned version. Such a root is exempt only while
    no source file of its crate contains the word `unsafe`."""

    pins: dict[str, tuple[str, str]] = field(default_factory=dict)
    forbidden_features: dict[str, tuple[str, ...]] = field(default_factory=dict)
    no_attribute: dict[str, str] = field(default_factory=dict)


# The TIFF writer's Deflate tree (TC2): version and `.crate` SHA-256 from the lock.
TIFF_POLICY = Policy(
    pins={
        "miniz_oxide": (
            "0.9.1",
            "b63fbc4a50860e98e7b2aa7804ded1db5cbc3aff9193adaff57a6931bf7c4b4c",
        ),
        "adler2": (
            "2.0.1",
            "320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa",
        ),
    },
)

# The WebP writer's lossy and lossless codecs and their dependencies: version and `.crate` SHA-256 from the lock. Its
# lossy encoder runs without SIMD and without the VP8L alpha path (`simd`, `vp8l` off).
WEBP_POLICY = Policy(
    pins={
        "webp-lossy": (
            "0.2.0",
            "bfc9c13e93ed7f8a3ee9295fd2b5e95c7ad6f5ae820d192054faa2802ba59a0e",
        ),
        "image-webp": (
            "0.2.5",
            "7c8d2831f3eb9706eeac62164959a288f12c047a3c53b353c6c00d5d60eb5c7f",
        ),
        "byteorder-lite": (
            "0.1.0",
            "8f1fe948ff07f4bd06c30984e69f5b4899c516a3ef74f34df92a2df2ab535495",
        ),
        "quick-error": (
            "2.0.1",
            "a993555f31e5a609f617c12db6250dedcac1b0a85076912c436e6fc9b2c8e6a3",
        ),
    },
    forbidden_features={"webp-lossy": ("simd", "vp8l")},
    # quick-error 2.0.1 is macro-only (`macro_rules!`, no `unsafe` token), and image-webp needs it: its root may lack the
    # attribute at this version only.
    no_attribute={"quick-error": "2.0.1"},
)

POLICIES = {
    "opencdr-tiff-writer": TIFF_POLICY,
    "opencdr-webp-writer": WEBP_POLICY,
}


def policy_for(package: str) -> Policy:
    """The policy of a writer package. Any other package is a gate error, never an empty policy that passes everything."""
    policy = POLICIES.get(package)
    if policy is None:
        known = ", ".join(sorted(POLICIES))
        raise GateError(
            f"no forbid policy for package {package}: the gate knows {known}"
        )
    return policy


def cargo(args: list[str], what: str) -> str:
    """The standard output of one `cargo` query, or a gate error naming what it was asked for."""
    done = subprocess.run(["cargo", *args], capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise GateError(done.stderr.strip() or f"{what} failed")
    return done.stdout


def cargo_tree(manifest: Path, package: str) -> list[Key]:
    """The (name, version) of every crate in the normal tree of `package` on the wasm32 target, from the lock."""
    stdout = cargo(
        [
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
        ],
        f"cargo tree for {package}",
    )
    keys: list[Key] = []
    for line in stdout.splitlines():
        fields = line.split()
        if len(fields) < 2 or not fields[1].startswith("v"):
            continue
        key = (fields[0], fields[1][1:])
        if key not in keys:
            keys.append(key)
    if not keys:
        raise GateError(f"cargo tree printed no crates for {package}")
    return keys


def cargo_features(manifest: Path, package: str) -> list[tuple[str, str]]:
    """The (crate, feature) pairs on in the normal tree of `package` on the wasm32 target."""
    stdout = cargo(
        [
            "tree",
            "--locked",
            "--manifest-path",
            str(manifest),
            "-p",
            package,
            "-e",
            "normal,features",
            "--target",
            TARGET,
            "--prefix",
            "none",
        ],
        f"cargo tree --features for {package}",
    )
    pairs: list[tuple[str, str]] = []
    for line in stdout.splitlines():
        match = FEATURE_LINE.match(line)
        if match and (match.group(1), match.group(2)) not in pairs:
            pairs.append((match.group(1), match.group(2)))
    return pairs


def cargo_metadata(manifest: Path) -> dict[Key, dict]:
    """Every package of the lock, with its targets, keyed by name and version."""
    stdout = cargo(
        [
            "metadata",
            "--locked",
            "--format-version",
            "1",
            "--manifest-path",
            str(manifest),
        ],
        "cargo metadata",
    )
    return {
        (entry["name"], entry["version"]): entry
        for entry in json.loads(stdout)["packages"]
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


def has_unsafe_token(package_root: Path) -> bool:
    """Whether any Rust source file under `package_root` contains the word `unsafe`."""
    return any(
        UNSAFE_TOKEN.search(path.read_text(encoding="utf-8", errors="replace"))
        for path in package_root.rglob("*.rs")
    )


def check_tree(
    index: dict[Key, dict],
    tree: list[Key],
    locked: dict[Key, str | None],
    policy: Policy,
) -> list[str]:
    """The violations of `tree`: forbid in every library root (or an exempt root with no `unsafe`), no build script or
    proc-macro, and the policy's pins."""
    exempt = policy.no_attribute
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
            if FORBID.search(text):
                continue
            if exempt.get(name) == version and not has_unsafe_token(
                Path(entry["manifest_path"]).parent
            ):
                continue
            problems.append(f"{label}: its library root lacks #![forbid(unsafe_code)]")
    names = {name: version for name, version in tree}
    for name, (version, digest) in policy.pins.items():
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


def feature_problems(
    manifest: Path, package: str, forbidden: dict[str, tuple[str, ...]]
) -> list[str]:
    """The forbidden features that are on in the normal tree of `package`."""
    problems: list[str] = []
    for crate, feature in cargo_features(manifest, package):
        if feature in forbidden.get(crate, ()):
            problems.append(
                f'{crate} feature "{feature}" is on, the trust gate turns it off'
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
        policy = policy_for(args.package)
        tree = cargo_tree(manifest, args.package)
        index = cargo_metadata(manifest)
        locked = locked_checksums(manifest.parent / "Cargo.lock")
        features = feature_problems(manifest, args.package, policy.forbidden_features)
    except GateError as error:
        print(f"forbid-gate: {error}", file=sys.stderr)
        return 2
    problems = check_tree(index, tree, locked, policy) + features
    if problems:
        for problem in problems:
            print(f"forbid-gate: FAIL {problem}")
        return 1
    pinned = ", ".join(
        f"{name} {version}" for name, (version, _) in policy.pins.items()
    )
    print(
        f"forbid-gate: PASS {args.package}: {len(tree)} crates on {TARGET}, every library root "
        f"forbids unsafe code (or is an exempt crate at its pinned version), no build script or proc-macro"
        + (f", locked as pinned: {pinned}" if pinned else "")
        + (", forbidden features off" if policy.forbidden_features else "")
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
