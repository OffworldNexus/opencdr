#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Write THIRD-PARTY-NOTICES.md for every shipped package, or list the shipped target triples.

The licence policy is deny.toml; the owner's decisions (elections, components, packages, triples) are
tools/notices.toml. Each shipped triple is resolved with `cargo metadata --locked --all-features`, and the
normal dependency graph of each package's roots is walked; dev and build dependencies are not shipped.

Run: `uv run --no-project tools/notices.py generate` (writes target/notices/<package>/THIRD-PARTY-NOTICES.md),
or `uv run --no-project tools/notices.py triples` (one triple per line; `make deny` and `make notices` read it).

No output is written unless every package passes. Licence texts are copied, never printed; errors name a
crate, a version, a component or a file name, never file bytes.

Exit codes: 0 ok; 2 usage error, or an invalid deny.toml/notices.toml (an unknown --package counts); 3 a
licence policy violation (crate, version and expression are named); 4 nothing to do (the workspace has no
member crate, or a package names a root that is not one); 5 cargo metadata failed; 6 a licence text is
missing, unreadable, too large or not vendored; 7 the notices file cannot be written. Exit 1 is not used.

Importable: `load_notices`, `load_policy`, `build_document`, `render`.
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from collections.abc import Sequence
from pathlib import Path

import notices_cargo
from lfs_git import printable
from notices_cargo import Crate, Graph
from notices_config import Notices, PackageSpec, Policy, load_notices, load_policy
from notices_errors import (
    EXIT_OK,
    EXIT_USAGE,
    CargoError,
    ConfigError,
    NothingToDo,
    NoticesError,
    WriteError,
)
from notices_policy import component_entry, crate_entry
from notices_render import Document, render

VERSION = "1"
HERE = Path(__file__).resolve().parent
DENY_TOML = HERE.parent / "deny.toml"
NOTICES_TOML = HERE / "notices.toml"
NOTICES_DIR = HERE / "notices"
MANIFEST = Path("Cargo.toml")
OUT = Path("target/notices")
FILE_NAME = "THIRD-PARTY-NOTICES.md"
EXIT_CODES = """exit codes:
  0 ok; 2 usage or invalid config; 3 licence policy violation; 4 nothing to do;
  5 cargo metadata failed; 6 a licence text is missing; 7 the notices file cannot be written"""


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    try:
        args = parser.parse_args(sys.argv[1:] if argv is None else list(argv))
    except SystemExit as stop:
        return EXIT_OK if stop.code in (None, 0) else EXIT_USAGE
    try:
        if args.command == "triples":
            return _triples(args.config)
        return _generate(args)
    except NoticesError as error:
        print(f"notices: {printable(str(error))}", file=sys.stderr)
        return error.code


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="notices.py",
        description="Generate THIRD-PARTY-NOTICES.md per shipped package (issue #97).",
        epilog=EXIT_CODES,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--version", action="version", version=f"notices.py {VERSION}")
    commands = parser.add_subparsers(dest="command", required=True, metavar="COMMAND")

    generate = commands.add_parser(
        "generate", help="write one notices file per package"
    )
    generate.add_argument(
        "--package",
        action="append",
        default=[],
        metavar="NAME",
        help="package to write (repeatable; default: every package in tools/notices.toml)",
    )
    generate.add_argument(
        "--out",
        type=Path,
        default=OUT,
        metavar="DIR",
        help="output root (default: target/notices)",
    )
    generate.add_argument(
        "--manifest-path",
        type=Path,
        default=MANIFEST,
        metavar="PATH",
        help="the workspace Cargo.toml (default: ./Cargo.toml)",
    )
    generate.add_argument(
        "--deny-toml",
        type=Path,
        default=DENY_TOML,
        metavar="PATH",
        help="licence policy",
    )
    generate.add_argument(
        "--config",
        type=Path,
        default=NOTICES_TOML,
        metavar="PATH",
        help="owner decisions",
    )
    generate.add_argument(
        "--notices-dir",
        type=Path,
        default=NOTICES_DIR,
        metavar="DIR",
        help="licence texts",
    )

    triples = commands.add_parser(
        "triples", help="print the shipped target triples, one per line"
    )
    triples.add_argument(
        "--config",
        type=Path,
        default=NOTICES_TOML,
        metavar="PATH",
        help="owner decisions",
    )
    return parser


def build_document(
    spec: PackageSpec,
    graphs: Sequence[Graph],
    config: Notices,
    policy: Policy,
    notices_dir: Path,
) -> Document:
    """The decided contents of one package's notices file. Raises a NoticesError on any violation."""
    crates = [
        crate_entry(crate, policy, config.elections, notices_dir / "spdx")
        for crate in _third_party(spec, graphs)
    ]
    components = [
        component_entry(config.components[cid], policy, notices_dir / "components")
        for cid in spec.components
    ]
    return Document(
        package=spec.name,
        ijg_sentence=config.ijg_sentence,
        crates=tuple(crates),
        components=tuple(components),
    )


def _triples(config_path: Path) -> int:
    for triple in load_notices(config_path).triples:
        print(triple)
    return EXIT_OK


def _generate(args: argparse.Namespace) -> int:
    config = load_notices(args.config)
    policy = load_policy(args.deny_toml)
    names = _selected(config, args.package)
    if _declares_no_members(args.manifest_path):
        raise NothingToDo(
            "the workspace declares no member crate, so nothing ships yet"
        )
    graphs = [
        notices_cargo.load(args.manifest_path, triple) for triple in config.triples
    ]
    documents = [
        build_document(config.packages[name], graphs, config, policy, args.notices_dir)
        for name in names
    ]
    rendered = [(args.out / doc.package / FILE_NAME, render(doc)) for doc in documents]
    for target, text in rendered:
        _write(target, text)
        print(f"notices: wrote {printable(str(target))}")
    return EXIT_OK


def _declares_no_members(manifest: Path) -> bool:
    """A virtual manifest whose `members` list is empty: cargo refuses it, but it ships nothing, so exit 4."""
    try:
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return False  # unreadable or not TOML: cargo reports the real problem (exit 5)
    workspace = data.get("workspace")
    members = workspace.get("members") if isinstance(workspace, dict) else None
    return "package" not in data and members == []


def _selected(config: Notices, requested: Sequence[str]) -> list[str]:
    unknown = [name for name in requested if name not in config.packages]
    if unknown:
        raise ConfigError(
            f"no package named '{printable(unknown[0])}' in tools/notices.toml"
        )
    return sorted(set(requested)) if requested else sorted(config.packages)


def _third_party(spec: PackageSpec, graphs: Sequence[Graph]) -> list[Crate]:
    """The third-party crates the package links, across every shipped triple, sorted by name and version."""
    found: dict[str, Crate] = {}
    for graph in graphs:
        for cid in notices_cargo.reachable(graph, _roots(spec, graph)) - graph.members:
            crate = graph.crates.get(cid)
            if crate is None:
                raise CargoError(
                    "cargo metadata names a dependency it does not describe"
                )
            found.setdefault(cid, crate)
    return sorted(
        found.values(), key=lambda crate: (crate.name, crate.version, crate.id)
    )


def _roots(spec: PackageSpec, graph: Graph) -> set[str]:
    if not spec.roots:
        roots = set(graph.members)
    else:
        roots = set()
        for name in spec.roots:
            ids = graph.member_ids(name)
            if not ids:
                raise NothingToDo(
                    f"package '{spec.name}': root '{printable(name)}' is not a workspace member"
                )
            roots.update(ids)
    if not roots:
        raise NothingToDo(f"package '{spec.name}': the workspace has no member crate")
    return roots


def _write(target: Path, text: str) -> None:
    try:
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")
    except OSError as error:
        raise WriteError(
            f"cannot write {target.name} ({error.strerror or 'unknown error'})"
        ) from error


if __name__ == "__main__":
    raise SystemExit(main())
