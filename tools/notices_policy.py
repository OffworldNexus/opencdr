"""The licence decision for each shipped crate and component, and the licence texts that go with it.

A crate's manifest `license` must exist. An election (tools/notices.toml) must still match that expression
exactly, and then its elected alternative is the effective expression. The effective expression must be
satisfied by the allowed ids: deny.toml's allow list plus the crate's named exception. An unelected expression
that offers a choice must have every alternative allowed, or it needs an election first.

Texts: a single licence takes the crate's own licence files, minus the copyleft alternatives an election set
aside. For `A AND B` every AND-ed id needs a text of its own: the crate's file whose name carries that id's
family, else the standard SPDX text for it. A crate that ships no file at all gets the standard texts, labelled
as such, with the crate's `authors` as the copyright line. A licence text containing a control or bidirectional
character is refused (exit 6) rather than copied.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from pathlib import Path

from lfs_git import printable
from notices_cargo import Crate
from notices_config import Component, Election, Policy
from notices_errors import PolicyViolation, TextError
from notices_spdx import (
    COPYLEFT_FAMILIES,
    Node,
    SpdxError,
    alternatives,
    conjuncts,
    family,
    has_alternative,
    licence_ids,
    normalise,
    parse,
    prune,
    satisfied,
    terms,
    to_text,
)

IJG = "IJG"
LICENCE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")
MAX_TEXT_BYTES = 256 * 1024
MAX_SHOWN = 200
NO_FILE = "standard text; the crate ships no licence file"
# Refused in a licence text: C0 controls except tab and newline, DEL, C1 controls, the Arabic letter mark,
# and the bidirectional controls. Built from code points, so the source holds no invisible characters.
_REFUSED_CODES = [
    *range(0x09),
    *range(0x0B, 0x20),
    *range(0x7F, 0xA0),
    0x061C,
    0x200E,
    0x200F,
    *range(0x202A, 0x202F),
    *range(0x2066, 0x206A),
]
_UNSAFE = re.compile(
    "[" + "".join(re.escape(chr(code)) for code in _REFUSED_CODES) + "]"
)


@dataclass(frozen=True, slots=True)
class LicenceText:
    """One licence text as shipped: who uses it, what it is called, and its exact body."""

    owner: str
    label: str
    body: str


@dataclass(frozen=True, slots=True)
class CrateEntry:
    """A third-party crate's row: its effective expression, the note on how it was decided, and its texts."""

    name: str
    version: str
    expression: str
    origin: str  # the manifest expression when only its allowed alternative is shipped, else ""
    note: str
    ijg: bool
    texts: tuple[LicenceText, ...]


@dataclass(frozen=True, slots=True)
class ComponentEntry:
    """A component's row: its record, its texts, and whether it needs the IJG attribution."""

    component: Component
    texts: tuple[LicenceText, ...]
    ijg: bool


@dataclass(frozen=True, slots=True)
class _Decision:
    expression: str
    origin: str
    note: str
    node: Node
    set_aside: frozenset[str]


def crate_entry(
    crate: Crate, policy: Policy, elections: dict[str, Election], spdx_dir: Path
) -> CrateEntry:
    decision = _decide(crate, policy, elections)
    owner = _label(crate)
    files = _licence_files(crate.directory, decision.set_aside, owner)
    texts = _crate_texts(crate, decision, files, spdx_dir)
    note = "; ".join(part for part in (decision.note, "" if files else NO_FILE) if part)
    return CrateEntry(
        name=crate.name,
        version=crate.version,
        expression=decision.expression,
        origin=decision.origin,
        note=note,
        ijg=IJG in licence_ids(decision.node),
        texts=texts,
    )


def component_entry(
    component: Component, policy: Policy, components_dir: Path
) -> ComponentEntry:
    allowed = policy.allowed | component.accepted
    expressions = (component.spdx, *(part.spdx for part in component.parts))
    owner = f"component {component.id}"
    for expression in expressions:
        if not satisfied(_parse(expression, owner), allowed):
            shown = _show(expression)
            raise PolicyViolation(
                f"{owner}: licence '{shown}' is not allowed by deny.toml"
            )
    ijg = component.ijg or any(
        IJG in licence_ids(_parse(e, owner)) for e in expressions
    )
    base = components_dir / component.id
    texts = []
    for name in component.files:
        path = base / name
        if not path.is_file():
            raise TextError(f"{owner}: missing licence text '{_show(name)}'")
        texts.append(LicenceText(owner=owner, label=name, body=_read(path, owner)))
    return ComponentEntry(component=component, texts=tuple(texts), ijg=ijg)


def _decide(crate: Crate, policy: Policy, elections: dict[str, Election]) -> _Decision:
    owner = _label(crate)
    if crate.licence is None:
        raise PolicyViolation(f"{owner}: no licence field in its manifest")
    election = elections.get(crate.name)
    if election is None:
        expression, note, set_aside = normalise(crate.licence), "", frozenset()
    else:
        if election.source != crate.licence:
            shown = _show(crate.licence)
            raise PolicyViolation(
                f"{owner}: its licence no longer matches the reviewed election ('{shown}'); re-review it"
            )
        offered = alternatives(_parse(election.source, owner))
        expression = election.elected
        note = (
            f"elected {election.elected} from {election.source} ({election.decision})"
        )
        set_aside = _family_set(offered - {election.elected}) - _family_set(
            {election.elected}
        )
    node = _parse(expression, owner)
    allowed = policy.allowed_for(crate.name)
    if not satisfied(node, allowed):
        raise PolicyViolation(
            f"{owner}: licence '{_show(expression)}' is not allowed by deny.toml"
        )
    origin, effective = "", node
    if election is None and has_alternative(node):
        blocked = [
            term.text()
            for term in terms(node)
            if not satisfied(term, allowed)
            and family(term.licence) in COPYLEFT_FAMILIES
        ]
        if blocked:
            raise PolicyViolation(
                f"{owner}: unelected dual licence '{_show(expression)}' offers a copyleft "
                f"alternative ('{_show(blocked[0])}') that deny.toml does not allow: "
                "add an election to tools/notices.toml"
            )
        effective = prune(node, allowed)
        if effective != node:
            # cargo-deny passes `A OR B` when one side is allowed; only that side is shipped, with its own text.
            dropped = alternatives(node) - alternatives(effective)
            set_aside = set_aside | (
                _family_set(dropped) - _family_set(alternatives(effective))
            )
            origin, expression = expression, to_text(effective)
    return _Decision(
        expression=expression,
        origin=origin,
        note=note,
        node=effective,
        set_aside=set_aside,
    )


def _crate_texts(
    crate: Crate, decision: _Decision, files: list[Path], spdx_dir: Path
) -> tuple[LicenceText, ...]:
    owner = _label(crate)
    if len(conjuncts(decision.node)) == 1:
        if files:
            return tuple(
                LicenceText(owner=owner, label=path.name, body=_read(path, owner))
                for path in files
            )
        return _standard_texts(crate, sorted(licence_ids(decision.node)), spdx_dir)
    texts: list[LicenceText] = []
    seen: set[Path] = set()
    for part in conjuncts(decision.node):
        for licence in sorted(licence_ids(part)):
            matched = [p for p in files if family(licence) in p.name.upper()]
            if not matched:
                texts += _standard_texts(crate, [licence], spdx_dir)
                continue
            for path in matched:
                if path not in seen:
                    seen.add(path)
                    texts.append(
                        LicenceText(
                            owner=owner, label=path.name, body=_read(path, owner)
                        )
                    )
    return tuple(texts)


def _standard_texts(
    crate: Crate, licences: list[str], spdx_dir: Path
) -> list[LicenceText]:
    owner = _label(crate)
    authors = ", ".join(printable(author) for author in crate.authors) or "not stated"
    holders = f"Copyright holders (the crate's `authors` field): {authors}"
    standard = []
    for licence in licences:
        body = _spdx_body(licence, spdx_dir)
        label = f"standard text for {licence}; the crate ships no licence file for it"
        standard.append(
            LicenceText(owner=owner, label=label, body=f"{holders}\n\n{body}")
        )
    return standard


def _licence_files(
    directory: Path, set_aside: frozenset[str], owner: str
) -> list[Path]:
    """Licence files at depth 1 and 2 of the crate, plus anything under a LICENSES/ directory. Symlinks are skipped."""
    found: list[Path] = []
    for entry in _entries(directory, owner):
        if entry.is_file() and _wanted(entry.name, set_aside):
            found.append(entry)
        elif entry.is_dir() and entry.name.upper() == "LICENSES":
            found += [
                child
                for child in _entries(entry, owner)
                if child.is_file() and _kept(child.name, set_aside)
            ]
        elif entry.is_dir():
            found += [
                child
                for child in _entries(entry, owner)
                if child.is_file() and _wanted(child.name, set_aside)
            ]
    return found


def _entries(directory: Path, owner: str) -> list[Path]:
    try:
        children = sorted(directory.iterdir())
    except OSError as error:
        raise TextError(
            f"{owner}: cannot list its directory ({error.strerror or 'unknown error'})"
        ) from error
    return [child for child in children if not child.is_symlink()]


def _wanted(name: str, set_aside: frozenset[str]) -> bool:
    return name.upper().startswith(LICENCE_PREFIXES) and _kept(name, set_aside)


def _kept(name: str, set_aside: frozenset[str]) -> bool:
    upper = name.upper()
    return not any(family_name in upper for family_name in set_aside)


def _read(path: Path, owner: str) -> str:
    name = printable(path.name)
    try:
        if path.stat().st_size > MAX_TEXT_BYTES:
            raise TextError(f"{owner}: '{name}' is larger than {MAX_TEXT_BYTES} bytes")
        raw = path.read_bytes()
    except OSError as error:
        raise TextError(
            f"{owner}: cannot read '{name}' ({error.strerror or 'unknown error'})"
        ) from error
    text = raw.decode("utf-8", "replace").replace("\r\n", "\n").rstrip()
    if _UNSAFE.search(text):
        raise TextError(
            f"{owner}: '{name}' contains a control or bidirectional character, so it is not copied"
        )
    return text + "\n"


def _spdx_body(licence: str, spdx_dir: Path) -> str:
    path = spdx_dir / f"{licence}.txt"
    if not path.is_file():
        raise TextError(f"no standard text is vendored for licence '{_show(licence)}'")
    return _read(path, f"standard text {licence}")


def _parse(expression: str, owner: str) -> Node:
    try:
        return parse(expression)
    except SpdxError as error:
        raise PolicyViolation(
            f"{owner}: licence '{_show(expression)}' is not a valid SPDX expression"
        ) from error


def _family_set(texts: frozenset[str]) -> frozenset[str]:
    return frozenset(family(text) for text in texts)


def _label(crate: Crate) -> str:
    return f"{printable(crate.name)} {printable(crate.version)}"


def _show(text: str) -> str:
    return printable(text)[:MAX_SHOWN]
