"""What cargo says a target triple links: `cargo metadata` per shipped triple, and the walk over it.

Only normal dependency edges count: a dev or build dependency is not shipped. An edge with no `dep_kinds`
entry is treated as normal, the conservative reading. Workspace members are the roots' own code and are never
third-party. Every field read from metadata is type-checked: a crate can write anything into its manifest, so
a wrong type is ignored or reported, never a crash.
"""

from __future__ import annotations

import json
import subprocess
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from pathlib import Path

from lfs_git import printable
from notices_errors import CargoError

MAX_MESSAGE = 300


@dataclass(frozen=True, slots=True)
class Crate:
    """One package in a triple's resolved graph. `licence` is the manifest `license` field, if any."""

    id: str
    name: str
    version: str
    licence: str | None
    authors: tuple[str, ...]
    directory: Path


@dataclass(frozen=True, slots=True)
class Graph:
    """One triple's resolved graph: every package, the workspace members, and the normal dependency edges."""

    crates: dict[str, Crate]
    members: frozenset[str]
    edges: dict[str, tuple[str, ...]]

    def member_ids(self, name: str) -> tuple[str, ...]:
        return tuple(
            sorted(cid for cid in self.members if self.crates[cid].name == name)
        )


def load(manifest: Path, triple: str) -> Graph:
    """The resolved graph of the workspace for one target triple, from `cargo metadata --locked`."""
    argv = [
        "cargo",
        "metadata",
        "--format-version",
        "1",
        "--locked",
        "--all-features",
        "--filter-platform",
        triple,
        "--manifest-path",
        str(manifest),
    ]
    try:
        done = subprocess.run(argv, capture_output=True, check=False)
    except OSError as error:
        raise CargoError(
            f"cannot run cargo ({error.strerror or 'unknown error'})"
        ) from error
    if done.returncode != 0:
        raise CargoError(
            f"cargo metadata failed for {triple}: {_first_line(done.stderr)}"
        )
    try:
        data = json.loads(done.stdout)
    except ValueError as error:
        raise CargoError(
            f"cargo metadata printed no valid JSON for {triple}"
        ) from error
    if not isinstance(data, dict):
        raise CargoError(f"cargo metadata printed no object for {triple}")
    return _graph(data)


def reachable(graph: Graph, roots: Iterable[str]) -> set[str]:
    """Every package reachable from `roots` over normal edges (iterative, so depth cannot overflow)."""
    seen = set(roots)
    pending = list(seen)
    while pending:
        for dep in graph.edges.get(pending.pop(), ()):
            if dep not in seen:
                seen.add(dep)
                pending.append(dep)
    return seen


def _first_line(raw: bytes) -> str:
    lines = raw.decode("utf-8", "replace").strip().splitlines()
    return printable(lines[0] if lines else "no message")[:MAX_MESSAGE]


def _graph(data: Mapping[str, object]) -> Graph:
    crates: dict[str, Crate] = {}
    for item in _list(data.get("packages")):
        crate = _crate(item)
        if crate is not None:
            crates[crate.id] = crate
    members = frozenset(
        cid for cid in _strings(data.get("workspace_members")) if cid in crates
    )
    resolve = data.get("resolve")
    if not isinstance(resolve, dict):
        raise CargoError("cargo metadata has no resolve graph")
    edges = {
        _str(node.get("id")): tuple(_normal_deps(node))
        for node in _list(resolve.get("nodes"))
    }
    for member in sorted(members):
        if member not in edges:
            name = printable(crates[member].name)
            raise CargoError(
                f"cargo metadata has no resolve node for workspace member '{name}'"
            )
    return Graph(crates=crates, members=members, edges=edges)


def _crate(item: Mapping[str, object]) -> Crate | None:
    cid, name, manifest = (
        _str(item.get("id")),
        _str(item.get("name")),
        _str(item.get("manifest_path")),
    )
    if not cid or not name or not manifest:
        return None
    licence = item.get("license")
    return Crate(
        id=cid,
        name=name,
        version=_str(item.get("version")),
        licence=licence if isinstance(licence, str) and licence.strip() else None,
        authors=_strings(item.get("authors")),
        directory=Path(manifest).parent,
    )


def _normal_deps(node: Mapping[str, object]) -> list[str]:
    found: list[str] = []
    for dep in _list(node.get("deps")):
        kinds = _list(dep.get("dep_kinds"))
        if not kinds or any(kind.get("kind") is None for kind in kinds):
            pkg = _str(dep.get("pkg"))
            if pkg:
                found.append(pkg)
    return found


def _list(value: object) -> list[Mapping[str, object]]:
    if not isinstance(value, list):
        return []
    return [item for item in value if isinstance(item, dict)]


def _strings(value: object) -> tuple[str, ...]:
    if not isinstance(value, list):
        return ()
    return tuple(item for item in value if isinstance(item, str))


def _str(value: object) -> str:
    return value if isinstance(value, str) else ""
