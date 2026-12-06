"""SPDX licence expressions for the notices generator: parse, normalise, and decide what is allowed.

Grammar (what cargo and SPDX 2.3 use): `WITH` binds tightest, then `AND`, then `OR`; parentheses group.
An expression is satisfied when the allowed licence ids make it true. The input is metadata written by third
parties, so the parser bounds the length and the nesting and raises SpdxError with a fixed message; it never
echoes the text.
"""

from __future__ import annotations

import re
from collections.abc import Collection, Iterator
from dataclasses import dataclass

MAX_LENGTH = 512
MAX_DEPTH = 16
LLVM_EXCEPTION = "LLVM-exception"
# Copyleft families: never a shipped choice, and never accepted for a component (owner decision #70).
COPYLEFT_FAMILIES = frozenset({"GPL", "LGPL", "AGPL", "CDDL", "EUPL", "MPL"})
_STRAY = re.compile(r"[^A-Za-z0-9.+\-()\s]")
_TOKEN = re.compile(r"[()]|[A-Za-z0-9.+\-]+")
_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9.+\-]*")
_OPERATORS = frozenset({"AND", "OR", "WITH"})


class SpdxError(ValueError):
    """The expression is not a valid SPDX licence expression, or is too long or nested too deeply."""


@dataclass(frozen=True, slots=True)
class Term:
    """One licence id, optionally with an exception: `Apache-2.0 WITH LLVM-exception`."""

    licence: str
    exception: str | None = None

    def text(self) -> str:
        if self.exception is None:
            return self.licence
        return f"{self.licence} WITH {self.exception}"


@dataclass(frozen=True, slots=True)
class Compound:
    """`AND` or `OR` over two or more items."""

    op: str
    items: tuple[Node, ...]


Node = Term | Compound


def normalise(text: str) -> str:
    """cargo's legacy `/` separator means OR (`MIT/Apache-2.0`)."""
    return re.sub(r"\s*/\s*", " OR ", text.strip())


def parse(text: str) -> Node:
    if len(text) > MAX_LENGTH:
        raise SpdxError("licence expression is too long")
    if _STRAY.search(text):
        raise SpdxError("licence expression has a character SPDX does not allow")
    return _Parser(_TOKEN.findall(text)).parse()


def terms(node: Node) -> Iterator[Term]:
    if isinstance(node, Term):
        yield node
        return
    for item in node.items:
        yield from terms(item)


def alternatives(node: Node) -> frozenset[str]:
    """Every term as written (`Apache-2.0 WITH LLVM-exception` stays whole): what an election may elect."""
    return frozenset(term.text() for term in terms(node))


def family(text: str) -> str:
    """The family of a licence id: `GPL-2.0-only` and `LGPL-2.1-or-later` are GPL and LGPL, `MIT` is MIT."""
    return re.split(r"[-.\s]", text, maxsplit=1)[0].upper()


def has_alternative(node: Node) -> bool:
    """True when some `OR` offers a choice anywhere in the expression."""
    if isinstance(node, Term):
        return False
    return node.op == "OR" or any(has_alternative(item) for item in node.items)


def conjuncts(node: Node) -> tuple[Node, ...]:
    """The top-level `AND` items (`(MIT OR Apache-2.0) AND IJG` has two), or the node itself."""
    if isinstance(node, Compound) and node.op == "AND":
        return node.items
    return (node,)


def prune(node: Node, allowed: Collection[str]) -> Node:
    """The expression with every unsatisfied `OR` alternative removed: what cargo-deny reads `A OR B` as when only
    one side is allowed. Only call it on an expression that `satisfied` accepts."""
    if isinstance(node, Term):
        return node
    if node.op == "OR":
        kept = [prune(item, allowed) for item in node.items if satisfied(item, allowed)]
        return kept[0] if len(kept) == 1 else Compound("OR", tuple(kept))
    return Compound("AND", tuple(prune(item, allowed) for item in node.items))


def to_text(node: Node) -> str:
    """The expression as SPDX text, parenthesising a nested operator of the other kind."""
    if isinstance(node, Term):
        return node.text()
    parts = [
        f"({to_text(item)})"
        if isinstance(item, Compound) and item.op != node.op
        else to_text(item)
        for item in node.items
    ]
    return f" {node.op} ".join(parts)


def licence_ids(node: Node) -> frozenset[str]:
    """Every licence id and exception id the expression names: what a licence text is needed for."""
    found: set[str] = set()
    for term in terms(node):
        found.add(term.licence)
        if term.exception is not None:
            found.add(term.exception)
    return frozenset(found)


def satisfied(node: Node, allowed: Collection[str]) -> bool:
    """True when the allowed ids make the expression true. `X WITH LLVM-exception` needs only `X` allowed."""
    if isinstance(node, Term):
        return _term_allowed(node, allowed)
    results = (satisfied(item, allowed) for item in node.items)
    return all(results) if node.op == "AND" else any(results)


def _term_allowed(term: Term, allowed: Collection[str]) -> bool:
    if term.exception is None:
        return term.licence in allowed
    if term.text() in allowed:
        return True
    return term.exception == LLVM_EXCEPTION and term.licence in allowed


class _Parser:
    """Recursive descent over the tokens; every level passes the nesting depth down, so depth is bounded."""

    def __init__(self, tokens: list[str]) -> None:
        self._tokens = tokens
        self._at = 0

    def parse(self) -> Node:
        node = self._or(0)
        if self._peek() is not None:
            raise SpdxError("unexpected token in licence expression")
        return node

    def _peek(self) -> str | None:
        return self._tokens[self._at] if self._at < len(self._tokens) else None

    def _take(self) -> str:
        token = self._peek()
        if token is None:
            raise SpdxError("licence expression ends too early")
        self._at += 1
        return token

    def _or(self, depth: int) -> Node:
        items = [self._and(depth)]
        while self._peek() == "OR":
            self._at += 1
            items.append(self._and(depth))
        return items[0] if len(items) == 1 else Compound("OR", tuple(items))

    def _and(self, depth: int) -> Node:
        items = [self._with(depth)]
        while self._peek() == "AND":
            self._at += 1
            items.append(self._with(depth))
        return items[0] if len(items) == 1 else Compound("AND", tuple(items))

    def _with(self, depth: int) -> Node:
        if self._peek() == "(":
            if depth >= MAX_DEPTH:
                raise SpdxError("licence expression nests too deeply")
            self._at += 1
            inner = self._or(depth + 1)
            if self._take() != ")":
                raise SpdxError("licence expression has an unclosed parenthesis")
            return inner
        licence = self._licence_id()
        if self._peek() == "WITH":
            self._at += 1
            return Term(licence, self._licence_id())
        return Term(licence)

    def _licence_id(self) -> str:
        token = self._take()
        if token in _OPERATORS or token in {"(", ")"} or _ID.fullmatch(token) is None:
            raise SpdxError("licence expression has a misplaced operator or id")
        return token
