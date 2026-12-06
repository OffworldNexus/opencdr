# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""The optional `[policy]` table of a corpus manifest (skill cve-corpus, corpus/README.md).

A manifest may carry `[policy]`: the Policy settings its entry runs under (for example the metadata
groups it keeps, so the oracle can tell a dropped out-of-group field from a leak). It is data for the
outcome oracle. This module only bounds its shape: which keys exist and what they mean belong to the
policy crate, so a key is checked for its spelling and a value for its type and size, never for its
meaning. A manifest without the table is unchanged and its `policy` is empty.

Messages name a key only once it matches the key rule, so no manifest text is echoed.
"""

from __future__ import annotations

import re
from collections.abc import Mapping
from types import MappingProxyType

from cve_model import PolicyValue, Problem

KEY_RE = re.compile(r"[a-z][a-z0-9_]{0,63}")
MAX_KEYS = 32
MAX_ITEMS = 64
MAX_TEXT = 256
MAX_INT = 2**53


def _text_ok(text: object) -> bool:
    return isinstance(text, str) and len(text) <= MAX_TEXT and text.isprintable()


def _value_ok(value: object) -> bool:
    if isinstance(value, bool):
        return True
    if isinstance(value, int):
        return abs(value) <= MAX_INT
    if isinstance(value, list):
        return len(value) <= MAX_ITEMS and all(_text_ok(item) for item in value)
    return _text_ok(value)


def check(rel: str, table: Mapping[str, object]) -> list[Problem]:
    """The problems of a `[policy]` table: too many keys, a badly spelt key, or a value that is not a
    bool, an integer, a short printable string or a short list of such strings."""
    found: list[Problem] = []

    def bad(message: str) -> None:
        found.append(Problem("CVE_MANIFEST_POLICY", f"{rel}: policy {message}"))

    if len(table) > MAX_KEYS:
        bad(f"table holds more than {MAX_KEYS} keys")
    for key, value in table.items():
        if not KEY_RE.fullmatch(key):
            bad("table has a key that is not a lowercase setting name")
        elif not _value_ok(value):
            bad(
                f"key '{key}' must be a bool, an integer, a printable string or a list of printable strings "
                f"(at most {MAX_ITEMS} items of {MAX_TEXT} characters)"
            )
    return found


def freeze(table: object) -> Mapping[str, PolicyValue]:
    """The validated table as a read-only mapping, lists as tuples; empty when there is no table."""
    if not isinstance(table, dict):
        return MappingProxyType({})
    return MappingProxyType(
        {k: tuple(v) if isinstance(v, list) else v for k, v in table.items()}
    )
