"""Load and validate the two data files the notices generator reads.

deny.toml is the licence policy (the allow list and the named per-crate exceptions). tools/notices.toml holds
the owner's decisions as data: the shipped triples, the elections, the components (non-Cargo code compiled
into a shipped guest) and the packages to notice. This module validates shape only; no decision is made here.
"""

from __future__ import annotations

import re
import tomllib
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from notices_errors import ConfigError
from notices_spdx import COPYLEFT_FAMILIES, SpdxError, alternatives, family, parse

_TRIPLE = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.\-]*")
_NAME = re.compile(r"[a-z0-9][a-z0-9\-]*")


@dataclass(frozen=True, slots=True)
class Policy:
    """deny.toml: the allowed licence ids, and the named exceptions per crate."""

    allowed: frozenset[str]
    exceptions: dict[str, frozenset[str]]

    def allowed_for(self, crate: str) -> frozenset[str]:
        return self.allowed | self.exceptions.get(crate, frozenset())


@dataclass(frozen=True, slots=True)
class Election:
    """A crate whose manifest offers a choice; `source` must equal the manifest expression exactly."""

    crate: str
    source: str
    elected: str
    decision: str


@dataclass(frozen=True, slots=True)
class Part:
    """One licensed part of a component, such as the emmalloc part of wasi-libc."""

    path: str
    spdx: str


@dataclass(frozen=True, slots=True)
class Component:
    """Non-Cargo code compiled into a shipped guest, with its licence texts and its decision record."""

    id: str
    name: str
    version: str
    spdx: str
    source: str
    files: tuple[str, ...]
    ijg: bool
    accepted: frozenset[str]
    parts: tuple[Part, ...]
    decision: str


@dataclass(frozen=True, slots=True)
class PackageSpec:
    """A shipped artefact: the workspace crates it links (empty = every member) and its components."""

    name: str
    roots: tuple[str, ...]
    components: tuple[str, ...]


@dataclass(frozen=True, slots=True)
class Notices:
    """tools/notices.toml, validated."""

    ijg_sentence: str
    triples: tuple[str, ...]
    elections: dict[str, Election]
    components: dict[str, Component]
    packages: dict[str, PackageSpec]


def load_policy(path: Path) -> Policy:
    licences = _table(_read_toml(path), "licenses", path.name)
    allowed = frozenset(_strings(licences, "allow", path.name))
    exceptions: dict[str, frozenset[str]] = {}
    for entry in _tables(licences, "exceptions", path.name):
        crate = _text(entry, "crate", path.name)
        allow = frozenset(_strings(entry, "allow", path.name))
        exceptions[crate] = exceptions.get(crate, frozenset()) | allow
    return Policy(allowed=allowed, exceptions=exceptions)


def load_notices(path: Path) -> Notices:
    return notices_from_data(_read_toml(path), path.name)


def notices_from_data(
    data: Mapping[str, object], where: str = "notices.toml"
) -> Notices:
    """Validate an already-parsed tools/notices.toml (the same validation `load_notices` applies)."""
    triples = tuple(_strings(data, "shipped_triples", where))
    if not triples or len(set(triples)) != len(triples):
        raise ConfigError(
            f"{where}: 'shipped_triples' must be a non-empty list without repeats"
        )
    for triple in triples:
        if _TRIPLE.fullmatch(triple) is None:
            raise ConfigError(f"{where}: '{triple}' is not a target triple")
    components = _components(data, where)
    return Notices(
        ijg_sentence=_text(data, "ijg_sentence", where),
        triples=triples,
        elections=_elections(data, where),
        components=components,
        packages=_packages(data, where, components),
    )


def _elections(data: Mapping[str, object], where: str) -> dict[str, Election]:
    found: dict[str, Election] = {}
    for entry in _tables(data, "election", where):
        election = Election(
            crate=_text(entry, "crate", where),
            source=_text(entry, "from", where),
            elected=_text(entry, "elected", where),
            decision=_text(entry, "decision", where),
        )
        if election.crate in found:
            raise ConfigError(f"{where}: two elections for '{election.crate}'")
        try:
            offered = alternatives(parse(election.source))
            parse(election.elected)
        except SpdxError as error:
            raise ConfigError(
                f"{where}: election for '{election.crate}' is not valid SPDX"
            ) from error
        if election.elected not in offered:
            raise ConfigError(
                f"{where}: '{election.elected}' is not an alternative of '{election.source}'"
            )
        found[election.crate] = election
    return found


def _components(data: Mapping[str, object], where: str) -> dict[str, Component]:
    found: dict[str, Component] = {}
    for entry in _tables(data, "component", where):
        cid = _text(entry, "id", where)
        if _NAME.fullmatch(cid) is None or cid in found:
            raise ConfigError(f"{where}: component id '{cid}' is invalid or repeated")
        component = Component(
            id=cid,
            name=_text(entry, "name", where),
            version=_text(entry, "version", where),
            spdx=_text(entry, "spdx", where),
            source=_text(entry, "source", where),
            files=_files(entry, where, cid),
            ijg=_flag(entry, "ijg", where),
            accepted=_accepted(entry, where, cid),
            parts=tuple(_part(p, where) for p in _tables(entry, "parts", where)),
            decision=_text(entry, "decision", where),
        )
        expressions = (component.spdx, *(part.spdx for part in component.parts))
        for expression in expressions:
            _check_expression(expression, f"{where}: component '{cid}'")
        found[cid] = component
    return found


def _accepted(entry: Mapping[str, object], where: str, cid: str) -> frozenset[str]:
    accepted = _strings(entry, "accepted", where)
    for licence in accepted:
        _check_expression(licence, f"{where}: component '{cid}' accepts")
        # A component may never accept a copyleft licence: the owner's decision (#70) is permissive-only shipping.
        if family(licence) in COPYLEFT_FAMILIES:
            raise ConfigError(
                f"{where}: component '{cid}' accepts '{licence}', a copyleft licence; refused"
            )
    return frozenset(accepted)


def _packages(
    data: Mapping[str, object], where: str, components: Mapping[str, Component]
) -> dict[str, PackageSpec]:
    found: dict[str, PackageSpec] = {}
    for entry in _tables(data, "package", where):
        name = _text(entry, "name", where)
        if _NAME.fullmatch(name) is None or name in found:
            raise ConfigError(f"{where}: package name '{name}' is invalid or repeated")
        chosen = tuple(_strings(entry, "components", where))
        unknown = [cid for cid in chosen if cid not in components]
        if unknown:
            raise ConfigError(f"{where}: package '{name}' names an unknown component")
        found[name] = PackageSpec(
            name=name,
            roots=tuple(_strings(entry, "roots", where)),
            components=chosen,
        )
    return found


def _part(entry: Mapping[str, object], where: str) -> Part:
    part = Part(path=_text(entry, "path", where), spdx=_text(entry, "spdx", where))
    _check_expression(part.spdx, f"{where}: part '{part.path}'")
    return part


def _files(entry: Mapping[str, object], where: str, cid: str) -> tuple[str, ...]:
    files = _strings(entry, "files", where)
    if not files:
        raise ConfigError(f"{where}: component '{cid}' lists no licence text")
    for name in files:
        path = PurePosixPath(name)
        if not name or path.is_absolute() or ".." in path.parts:
            raise ConfigError(
                f"{where}: component '{cid}' has a file path outside its directory"
            )
    return tuple(files)


def _check_expression(expression: str, owner: str) -> None:
    try:
        parse(expression)
    except SpdxError as error:
        raise ConfigError(
            f"{owner}: '{expression}' is not a valid SPDX expression"
        ) from error


def _read_toml(path: Path) -> dict[str, object]:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except OSError as error:
        raise ConfigError(
            f"cannot read {path.name}: {error.strerror or 'unknown error'}"
        ) from error
    except (tomllib.TOMLDecodeError, UnicodeDecodeError) as error:
        raise ConfigError(f"{path.name} is not valid TOML") from error


def _text(table: Mapping[str, object], key: str, where: str) -> str:
    value = table.get(key)
    if not isinstance(value, str) or not value:
        raise ConfigError(f"{where}: '{key}' must be a non-empty string")
    return value


def _strings(table: Mapping[str, object], key: str, where: str) -> list[str]:
    value = table.get(key, [])
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        raise ConfigError(f"{where}: '{key}' must be a list of strings")
    return value


def _tables(
    table: Mapping[str, object], key: str, where: str
) -> list[Mapping[str, object]]:
    value = table.get(key, [])
    if not isinstance(value, list) or not all(isinstance(item, dict) for item in value):
        raise ConfigError(f"{where}: '{key}' must be a list of tables")
    return value


def _table(table: Mapping[str, object], key: str, where: str) -> Mapping[str, object]:
    value = table.get(key)
    if not isinstance(value, dict):
        raise ConfigError(f"{where}: missing the [{key}] table")
    return value


def _flag(table: Mapping[str, object], key: str, where: str) -> bool:
    value = table.get(key, False)
    if not isinstance(value, bool):
        raise ConfigError(f"{where}: '{key}' must be true or false")
    return value
