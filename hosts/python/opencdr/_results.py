"""The results of a call: :class:`Disarmed` or :class:`Rejected`, both with a ``status`` field, and the conversion of the
native result dict into them. The native module returns plain dicts; this is the only place they become objects, and it
does no policy work: every field is the value the native host reported.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Literal

from opencdr._errors import UsageError

__all__ = ["Disarmed", "Encoder", "Matched", "Page", "Reason", "Rejected", "result_of"]


@dataclass(frozen=True, slots=True)
class Matched:
    """The alternative that produced the output: its 1-based position and its effective name."""

    position: int
    name: str


@dataclass(frozen=True, slots=True)
class Encoder:
    """The encoder that wrote the output: its pinned name and version."""

    name: str
    version: str


@dataclass(frozen=True, slots=True)
class Page:
    """One page of the output: its fitted size and its frame count (one for a still image)."""

    width: int
    height: int
    frames: int


@dataclass(frozen=True, slots=True)
class Disarmed:
    """A disarmed document. ``status`` is ``"disarmed"``; ``bytes`` is the only output to release.

    ``fitted``, ``background_applied``, the colour fields and ``metadata_dropped`` are the decoder's own account: they
    describe what an honest decoder did. ``color_space`` is the output's, from the verified headers. ``source_color_space``
    is ``None`` when the pages differ in colour.
    """

    status: Literal["disarmed"]
    bytes: bytes
    format: str
    matched: Matched
    fitted: bool
    background_applied: bool
    metadata_dropped: int
    pages: tuple[Page, ...]
    color_space: str
    source_color_space: str | None
    source_color_assumed: bool
    tone_mapping_applied: str | None
    gamut_mapping_applied: str | None
    encoder: Encoder


@dataclass(frozen=True, slots=True)
class Reason:
    """One alternative's refusal, listed by :class:`Rejected` when every alternative of a list is refused."""

    position: int
    name: str
    code: str
    key: str | None
    limit: int | tuple[int, int] | None
    allowed: tuple[str, ...]
    change: str


@dataclass(frozen=True, slots=True)
class Rejected:
    """A refused document. ``code`` is stable; ``key`` is the setting that changes it (``None`` when none does).

    ``limit`` is the scalar value of the limit in its key's unit (bytes, milliseconds, fuel units, pixels), or a
    ``(width, height)`` pair for a box. ``message`` is the rendered rejection: what, why and the change to make.
    ``reasons`` lists one :class:`Reason` per alternative when a list was refused.
    """

    status: Literal["rejected"]
    code: str
    key: str | None
    limit: int | tuple[int, int] | None
    allowed: tuple[str, ...]
    input_format: str | None
    why: str | None
    change: str
    message: str
    reasons: tuple[Reason, ...]


def result_of(result: dict[str, Any]) -> Disarmed | Rejected:
    """The result object of a native result dict. Only a usage error raises."""
    if result["status"] == "usage":
        raise UsageError(result["message"], key=result["key"], valid=result["valid"])
    if result["status"] == "rejected":
        return Rejected(
            status="rejected",
            code=result["code"],
            key=result["key"],
            limit=_limit(result["limit"]),
            allowed=tuple(result["allowed"]),
            input_format=result["input_format"],
            why=result["why"],
            change=result["change"],
            message=result["render"],
            reasons=tuple(_reason(entry) for entry in result["reasons"]),
        )
    matched = result["matched"]
    encoder = result["encoder"]
    return Disarmed(
        status="disarmed",
        bytes=result["bytes"],
        format=result["format"],
        matched=Matched(position=matched["position"], name=matched["name"]),
        fitted=result["fitted"],
        background_applied=result["background_applied"],
        metadata_dropped=result["metadata_dropped"],
        pages=tuple(Page(**page) for page in result["pages"]),
        color_space=result["color_space"],
        source_color_space=result["source_color_space"],
        source_color_assumed=result["source_color_assumed"],
        tone_mapping_applied=result["tone_mapping_applied"],
        gamut_mapping_applied=result["gamut_mapping_applied"],
        encoder=Encoder(name=encoder["name"], version=encoder["version"]),
    )


def _reason(entry: dict[str, Any]) -> Reason:
    return Reason(
        position=entry["position"],
        name=entry["name"],
        code=entry["code"],
        key=entry["key"],
        limit=_limit(entry["limit"]),
        allowed=tuple(entry["allowed"]),
        change=entry["change"],
    )


def _limit(value: Any) -> int | tuple[int, int] | None:
    if value is None or isinstance(value, int):
        return value
    width, height = value
    return (width, height)
