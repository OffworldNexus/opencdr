"""Markdown for one package's THIRD-PARTY-NOTICES.md. Deterministic: rows are sorted, texts are keyed by digest,
and nothing carries a timestamp. Every name or string taken from metadata passes through `printable` first.
"""

from __future__ import annotations

import hashlib
import re
from collections.abc import Iterable
from dataclasses import dataclass

from lfs_git import printable
from notices_policy import ComponentEntry, CrateEntry, LicenceText

OWN_LICENCE = (
    "OpenCDR itself is licensed under the Apache License, Version 2.0 "
    "(see LICENSE and NOTICE in the OpenCDR repository)."
)
NO_CRATES = "No third-party Cargo package is linked into this package."


@dataclass(frozen=True, slots=True)
class Document:
    """Everything one notices file says, already decided: no policy is applied while rendering."""

    package: str
    ijg_sentence: str
    crates: tuple[CrateEntry, ...]
    components: tuple[ComponentEntry, ...]


def render(doc: Document) -> str:
    lines = [f"# Third-party notices: {_plain(doc.package)}", "", OWN_LICENCE, ""]
    if any(entry.ijg for entry in (*doc.crates, *doc.components)):
        lines += ["## Required attribution", "", doc.ijg_sentence, ""]
    if doc.components:
        lines += _components(doc.components)
    lines += _packages(doc.crates)
    lines += _texts(doc)
    return "\n".join(lines).rstrip() + "\n"


def _components(entries: Iterable[ComponentEntry]) -> list[str]:
    lines = ["## Components", ""]
    for entry in entries:
        component = entry.component
        lines += [
            f"### {_plain(component.name)} {_plain(component.version)}",
            "",
            f"- Licence: {_plain(component.spdx)}",
            f"- Source: {_plain(component.source)}",
            f"- Texts: {', '.join(_plain(name) for name in component.files)}",
            f"- Decision: {_plain(component.decision)}",
        ]
        if component.parts:
            lines.append("- Parts:")
            lines += [
                f"  - {_plain(p.path)}: {_plain(p.spdx)}" for p in component.parts
            ]
        if component.accepted:
            accepted = ", ".join(sorted(_plain(item) for item in component.accepted))
            lines.append(
                f"- Accepted outside cargo-deny ({_plain(component.decision)}): {accepted}. "
                "cargo-deny never sees C code, so the acceptance is recorded in tools/notices.toml."
            )
        lines.append("")
    return lines


def _packages(crates: tuple[CrateEntry, ...]) -> list[str]:
    if not crates:
        return ["## Packages", "", NO_CRATES, ""]
    lines = [
        "## Packages",
        "",
        "| Package | Version | Licence | Note |",
        "| --- | --- | --- | --- |",
    ]
    for crate in crates:
        licence = _cell(crate.expression)
        if crate.origin:
            # `origin` passed the SPDX parser, so it holds only licence characters: no escaping needed.
            licence += f" (from `{crate.origin}`)"
        cells = (_cell(crate.name), _cell(crate.version), licence, _cell(crate.note))
        lines.append("| " + " | ".join(cells) + " |")
    return [*lines, ""]


def _texts(doc: Document) -> list[str]:
    uses: dict[str, tuple[str, set[str]]] = {}
    texts = [text for crate in doc.crates for text in crate.texts]
    texts += [text for entry in doc.components for text in entry.texts]
    for text in texts:
        body = text.body.rstrip("\n")
        digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
        _, owners = uses.setdefault(digest, (body, set()))
        owners.add(_owner(text))
    if not uses:
        return []
    lines = ["## Licence texts", ""]
    for digest, (body, owners) in sorted(uses.items()):
        fence = _fence(body)
        lines += [
            f"### Text sha256:{digest[:12]}",
            "",
            f"Used by: {'; '.join(sorted(owners))}",
            "",
            fence + "text",
            body,
            fence,
            "",
        ]
    return lines


def _owner(text: LicenceText) -> str:
    return f"{_plain(text.owner)} ({_plain(text.label)})"


def _fence(body: str) -> str:
    """A code fence longer than any backtick run in the text, so the text cannot close its own fence."""
    longest = max((len(run) for run in re.findall(r"`+", body)), default=0)
    return "`" * max(3, longest + 1)


_MARKDOWN = re.compile(r"([\\`*_\[\]<>|&])")


def _plain(text: str) -> str:
    """A metadata string as Markdown text: control characters escaped, and Markdown metacharacters backslashed,
    so a crate or file name cannot open a link (`[..](..)`), raw HTML (`<..>`), code or a table cell."""
    return _MARKDOWN.sub(r"\\\1", printable(text))


def _cell(text: str) -> str:
    return _plain(text)
