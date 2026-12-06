"""The exceptions of the OpenCDR Python host.

Only two things raise. A :class:`UsageError` is a wrong policy, raised before any input is read. An :class:`OpencdrError`
is an unexpected fault of the host itself, or a misuse such as an engine used after a fork. A document the policy refuses
is not an error: :func:`opencdr.disarm` returns a :class:`opencdr.Rejected` object.
"""

from __future__ import annotations

from collections.abc import Sequence

__all__ = ["OpencdrError", "UsageError"]


class OpencdrError(Exception):
    """The base of the errors OpenCDR raises: an unexpected host fault, or a misuse of an engine."""


class UsageError(OpencdrError, ValueError):
    """The policy is wrong, before any input is read.

    ``key`` names the setting at fault (``None`` when no key is); ``valid`` lists the valid choices, in the snake_case
    spelling of the Python keywords. ``str(error)`` is the usage message the CLI prints too.
    """

    code = "usage"

    def __init__(self, message: str, *, key: str | None, valid: Sequence[str]) -> None:
        super().__init__(message)
        self.key: str | None = key
        self.valid: tuple[str, ...] = tuple(valid)
