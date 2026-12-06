# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""The optional typed rejection code of a corpus manifest (skill cve-corpus, corpus/README.md).

An identify entry (`family = "identify"`, `expect = "rejected"`) may name the refusal it must get:
`expect_code` is `unsupported-format` or `unknown-format`, and `expect_input_format` names the format of
an `unsupported-format` refusal with the design's names (docs/design/images-ir.md §4.3). Those names are
not the manifest `format` vocabulary (`jp2` and `j2k` both name `jpeg2000` here), so the two are never
cross-checked. Both keys are flat strings from closed sets; a violation names its field, never its value.
A value that is not a string is CVE_MANIFEST_FIELD_TYPE, reported by cve_manifests.py.
"""

from __future__ import annotations

from collections.abc import Mapping

from cve_model import Problem

CODE_KEY = "expect_code"
FORMAT_KEY = "expect_input_format"
EXPECT_CODES = frozenset({"unsupported-format", "unknown-format"})
EXPECT_INPUT_FORMATS = frozenset(
    {
        "jpeg2000",
        "cr2",
        "crw",
        "orf",
        "rw2",
        "raf",
        "mrw",
        "x3f",
        "cr3",
        "avif",
        "heic",
        "heif",
        "svg",
        "raw",
    }
)
UNSUPPORTED = "unsupported-format"
UNKNOWN = "unknown-format"


def check(rel: str, data: Mapping[str, object]) -> list[Problem]:
    """The problems of the two optional keys; none when the entry has neither."""
    has_code, has_format = CODE_KEY in data, FORMAT_KEY in data
    if not (has_code or has_format):
        return []
    code, fmt = data.get(CODE_KEY), data.get(FORMAT_KEY)
    if (has_code and not isinstance(code, str)) or (
        has_format and not isinstance(fmt, str)
    ):
        return []
    found: list[str] = []
    if has_code:
        if code not in EXPECT_CODES:
            found.append(f"field '{CODE_KEY}' must be {UNSUPPORTED} or {UNKNOWN}")
        elif data.get("family") != "identify" or data.get("expect") != "rejected":
            found.append(
                f'field \'{CODE_KEY}\' needs family = "identify" and expect = "rejected"'
            )
        elif code == UNSUPPORTED and not has_format:
            found.append(f"field '{FORMAT_KEY}' is required with {UNSUPPORTED}")
        elif code == UNKNOWN and has_format:
            found.append(f"field '{FORMAT_KEY}' is not allowed with {UNKNOWN}")
    if has_format and fmt not in EXPECT_INPUT_FORMATS:
        found.append(f"field '{FORMAT_KEY}' must name an input format of the design")
    if has_format and not has_code:
        found.append(f"field '{FORMAT_KEY}' needs field '{CODE_KEY}'")
    return [Problem("CVE_MANIFEST_EXPECT_CODE", f"{rel}: {text}") for text in found]
