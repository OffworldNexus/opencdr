"""OpenCDR for Python: disarm a file into a fresh one that fits a policy.

The input is decoded in a sandboxed WebAssembly module, the intermediate representation it emits is checked by a
verifier, and a brand-new file is encoded from that verified representation alone. OpenCDR does not detect malicious
documents; the output depends only on the verified representation and the policy.

    from opencdr import Engine, Policy

    engine = Engine()  # keep one per process: the first disarm compiles the modules
    result = engine.disarm(data, Policy(kind="image", max_dimensions=(2048, 2048), output_format="png"))
    if result.status == "disarmed":
        open("clean.png", "wb").write(result.bytes)

The keys are the CLI's keys in snake_case (``max_dimensions``); camelCase is a usage error with a hint. A wrong policy
raises :class:`UsageError` when it is built. :meth:`Engine.disarm` returns a :class:`Disarmed` or a :class:`Rejected`
object, whose ``status`` says which; only a usage error raises. An :class:`Engine` may be shared by threads; it must not
be used in a process forked after it was created.
"""

from __future__ import annotations

import os
from collections.abc import Sequence
from typing import Final, Literal, TypedDict, Unpack

try:
    from . import _native
except ImportError as error:  # the extension is missing: say how to get it
    raise ImportError(
        "opencdr native module not found: reinstall opencdr; from a checkout run "
        "`make modules` then `uv sync --project hosts/python`",
        name="opencdr",
    ) from error

from opencdr._errors import OpencdrError, UsageError
from opencdr._results import (
    Disarmed,
    Encoder,
    Matched,
    Page,
    Reason,
    Rejected,
    result_of,
)

__all__ = [
    "Disarmed",
    "Encoder",
    "Engine",
    "Matched",
    "OpencdrError",
    "Page",
    "Policy",
    "PolicyKwargs",
    "Reason",
    "Rejected",
    "UsageError",
    "__version__",
    "disarm",
]

__version__: Final[str] = _native.__version__

Format = Literal["png", "jpeg", "gif", "webp", "bmp", "tiff"]
Size = int | str


class PolicyKwargs(TypedDict, total=False):
    """The keyword arguments of :class:`Policy`: the CLI's keys in snake_case. ``kind`` is the one required key."""

    name: str
    kind: Literal["image", "pages", "animation"]
    input_formats: Sequence[Format]
    max_dimensions: tuple[int, int]
    max_pixels: int
    oversize: Literal["fit", "reject"]
    channels: Literal["auto", "gray", "gray-alpha", "rgb", "rgba"]
    bit_depth: Literal[8, 16]
    color_space: Literal["srgb", "display-p3"]
    tone_mapping: Literal["none"]
    background: str
    metadata: Literal["none", "keep"]
    metadata_groups: Sequence[
        Literal["camera", "lens", "author", "capture-time", "exposure", "gps"]
    ]
    output_format: Literal["webp", "png", "jpeg", "tiff"]
    quality: int
    lossless: bool
    max_input_bytes: Size
    max_ir_bytes: Size
    max_output_bytes: Size
    max_memory: Size
    max_fuel: int
    max_time: str


class Policy:
    """One policy: what an alternative accepts and what it can afford, as keyword arguments only.

    Every key is checked when the policy is built: a wrong key or value raises :class:`UsageError` naming the valid
    choices. ``None`` means the key is not set. A list of policies is tried in order and the first that disarms wins.
    """

    __slots__ = ("_settings",)

    def __init__(self, **settings: Unpack[PolicyKwargs]) -> None:
        given = {key: value for key, value in settings.items() if value is not None}
        check = _native.check_policy([given])
        if check["status"] == "usage":
            raise UsageError(check["message"], key=check["key"], valid=check["valid"])
        self._settings: dict[str, object] = given

    def __repr__(self) -> str:
        return f"Policy({self._settings!r})"


class Engine:
    """One compiled host of the embedded modules, reused for every document.

    Building it is cheap; the modules compile on the first :meth:`disarm`. Keep one per process and share it between
    threads: the GIL is released while a document is disarmed. An engine created before a ``fork`` refuses to run in
    the child: create a new one there.
    """

    __slots__ = ("_host", "_pid")

    def __init__(self) -> None:
        self._host = _native.Engine()
        self._pid = os.getpid()

    def disarm(
        self, data: bytes | bytearray | memoryview, policy: Policy | Sequence[Policy]
    ) -> Disarmed | Rejected:
        """Disarms ``data`` under ``policy`` (or a list of policies, tried in order).

        Returns a :class:`Disarmed` (``status == "disarmed"``) or a :class:`Rejected` (``status == "rejected"``).

        :raises UsageError: the list of policies is wrong (empty, more than eight, repeated names, a non-text name).
        :raises TypeError: ``data`` is not bytes-like, or the policy is not a :class:`Policy`.
        :raises OpencdrError: the engine is used in a process forked after it was created.
        """
        if os.getpid() != self._pid:
            raise OpencdrError(
                "this Engine was created before a fork: create a new Engine in the child process"
            )
        return result_of(self._host.disarm(data, _settings_of(policy)))


def disarm(
    data: bytes | bytearray | memoryview, policy: Policy | Sequence[Policy]
) -> Disarmed | Rejected:
    """Disarms ``data`` under ``policy``, on an :class:`Engine` built for this one call.

    The modules compile again on every call: keep an :class:`Engine` when disarming more than one document.
    """
    return Engine().disarm(data, policy)


def _settings_of(policy: Policy | Sequence[Policy]) -> list[dict[str, object]]:
    if isinstance(policy, Policy):
        return [policy._settings]
    policies = list(policy)
    for item in policies:
        if not isinstance(item, Policy):
            raise TypeError("a policy list holds opencdr.Policy objects")
    return [item._settings for item in policies]
