"""npm package listings for tools/package_check.py: `npm pack --json` and `npm pack --dry-run` output.

Pure functions over text, with no I/O. `tools/` is on `sys.path` when package_check.py runs, so it can import this
module. Only npm's own header lines are skipped; any other line that does not parse is refused by its line number.
"""

from __future__ import annotations

import json
import re
from collections.abc import Sequence
from typing import Any


class ListingError(Exception):
    """An npm listing could not be parsed; the message names the line number or the fix."""


NPM_NOTICE = re.compile(r"(\d+(?:\.\d+)?)\s?(?:B|kB|MB|GB)\s+(\S.*)")
# npm's header lines, as they follow `npm notice`. Nothing else is skipped.
NPM_HEADERS = (
    "📦",
    "===",
    "name:",
    "version:",
    "filename:",
    "package size:",
    "unpacked size:",
    "shasum:",
    "integrity:",
    "total files:",
    "bundled ",
    "Tarball",
)


def json_names(text: str) -> list[str]:
    """The member paths of `npm pack --json` output (one pack object, or a list of them)."""
    try:
        document: Any = json.loads(text)
    except json.JSONDecodeError as error:
        msg = f"not a valid npm pack --json listing (line {error.lineno}); fix: regenerate it with --json"
        raise ListingError(msg) from error
    except (ValueError, RecursionError) as error:
        msg = "not a valid npm pack --json listing; fix: regenerate it with --json"
        raise ListingError(msg) from error
    packs = document if isinstance(document, list) else [document]
    names: list[str] = []
    for pack in packs:
        files = pack.get("files") if isinstance(pack, dict) else None
        if not isinstance(files, list):
            msg = "not an npm pack --json listing (no files array); fix: regenerate it with --json"
            raise ListingError(msg)
        names.extend(
            item["path"]
            for item in files
            if isinstance(item, dict) and isinstance(item.get("path"), str)
        )
    return names


def dry_run_names(lines: Sequence[str]) -> list[str]:
    """The member paths of `npm pack --dry-run` output. `npm notice <size> <path>` lines are members; padded
    sizes and spaced units parse. npm's header lines and `npm WARN` lines are skipped. Any other line is refused
    by its number, never by its text."""
    names: list[str] = []
    for number, raw in enumerate(lines, 1):
        line = raw.strip()
        if not line:
            continue
        if not line.startswith("npm notice"):
            if line.startswith("npm WARN"):
                continue
            msg = f"unrecognised line {number} in npm dry-run output; fix: use `npm pack --json`"
            raise ListingError(msg)
        body = line[len("npm notice") :].strip()
        if not body or body.startswith(NPM_HEADERS):
            continue
        match = NPM_NOTICE.fullmatch(body)
        if match is None:
            msg = f"unrecognised npm notice line {number}; fix: use `npm pack --json`"
            raise ListingError(msg)
        names.append(match.group(2).strip())
    return names
