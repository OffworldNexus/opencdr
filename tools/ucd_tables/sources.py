"""The pinned UCD 18.0.0 input files: read from the cache (or fetched), checked against their SHA-256 pins, parsed line by line.

Nothing here reads the environment. The caller passes the cache directory; `tools/gen_ucd_tables.py` (the
command line) is the composition root.
"""

from __future__ import annotations

import hashlib
import os
import re
import urllib.error
import urllib.request
from collections.abc import Iterator
from pathlib import Path

GENERATOR_VERSION = 2
UCD_VERSION = "18.0.0"
UCD_BASE_URL = f"https://www.unicode.org/Public/{UCD_VERSION}/ucd/"
CODE_POINTS = 0x110000
MAX_UCD_BYTES = 8 * 1024 * 1024

# (file name, path under ucd/, SHA-256). Recorded when the files were pinned; a changed file is a new pin.
UCD_FILES: tuple[tuple[str, str, str], ...] = (
    (
        "UnicodeData.txt",
        "UnicodeData.txt",
        "0736451de439ae7baf1425136617da495e09ee5afbe6e394374db7009ea08950",
    ),
    (
        "DerivedGeneralCategory.txt",
        "extracted/DerivedGeneralCategory.txt",
        "d6b151d2d40ee9b1876d26f417980f45ffae47b6055ccf7203cb31f07a030f94",
    ),
    (
        "DerivedNormalizationProps.txt",
        "DerivedNormalizationProps.txt",
        "98ac7f67d985fe781e317f6182e885e94cabb0c314769e6dd73e48b226931ccd",
    ),
    (
        "DerivedJoiningType.txt",
        "extracted/DerivedJoiningType.txt",
        "e2408ff2c92b175b0f7bf62c989bbb54c7b077528fe31f8d69b96fa09e7d61ed",
    ),
    (
        "DerivedCoreProperties.txt",
        "DerivedCoreProperties.txt",
        "09c928886a178fcafd93c29e4bd59073a058e5a100b716d425cb563ab50f68c9",
    ),
    (
        "PropList.txt",
        "PropList.txt",
        "f438f532e8737bb8a2702126cdf9c4af5e357c58c7acf9d9eb2fc7c1a1d955d6",
    ),
    (
        "emoji-variation-sequences.txt",
        "emoji/emoji-variation-sequences.txt",
        "ff1707564aa1f1b2fcf4ec92d609d4cb26940bc0d4dcf07f5328ad6879e84da3",
    ),
    (
        # #178: the full composition exclusions (with the singletons and the non-starter decompositions, which
        # the generator derives), for the primary composites of the `composing` table.
        "CompositionExclusions.txt",
        "CompositionExclusions.txt",
        "c759b100e9ae8960ae6b50fc5765950a7581fd9f30d4ef95f68f25a6d97e818e",
    ),
)

_CODE_POINT = re.compile(r"[0-9A-F]{4,6}")


class UcdError(Exception):
    """A UCD file cannot be used. The message names the file and line, never the file's text."""


def load_files(cache: Path) -> dict[str, str]:
    """Each pinned file's text, from `cache` when its bytes match the pin, else fetched and stored.

    Each file is read once: the same buffer is hashed and decoded, so the bytes checked are the bytes parsed.
    """
    files: dict[str, str] = {}
    for name, relative, pin in UCD_FILES:
        path = cache / name
        data = path.read_bytes() if path.is_file() else b""
        if hashlib.sha256(data).hexdigest() != pin:
            data = _download(name, UCD_BASE_URL + relative)
            if hashlib.sha256(data).hexdigest() != pin:
                raise UcdError(
                    f"{name}: the fetched file does not match its pinned SHA-256"
                )
            _store(cache, path, data)
        try:
            files[name] = data.decode("utf-8")
        except UnicodeDecodeError as error:
            raise UcdError(f"{name}: not UTF-8") from error
    return files


def _download(name: str, url: str) -> bytes:
    if not url.startswith("https://"):
        raise UcdError(f"{name}: refusing a non-https URL")
    request = urllib.request.Request(
        url, headers={"User-Agent": "opencdr-ucd-generator"}
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            data: bytes = response.read(MAX_UCD_BYTES + 1)
    except (urllib.error.URLError, OSError) as error:
        raise UcdError(
            f"{name}: could not fetch the pinned UCD file ({error.__class__.__name__})"
        ) from error
    if len(data) > MAX_UCD_BYTES:
        raise UcdError(f"{name}: larger than the {MAX_UCD_BYTES}-byte limit")
    return data


def _store(cache: Path, path: Path, data: bytes) -> None:
    cache.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + ".part")
    partial.write_bytes(data)
    os.replace(partial, path)


def hex_cp(value: int) -> str:
    """A code point as uppercase hex with at least four digits: the form every output uses."""
    return f"0x{value:04X}"


def pin_lines(prefix: str) -> list[str]:
    """The header that records the UCD version, the generator version and every input file's SHA-256."""
    lines = [
        f"{prefix}Unicode Character Database {UCD_VERSION}; generator {GENERATOR_VERSION}.",
        f"{prefix}Input files (SHA-256):",
    ]
    lines += [f"{prefix}  {pin}  {name}" for name, _, pin in UCD_FILES]
    return lines


def records(
    name: str, text: str, *, comments: bool = True
) -> Iterator[tuple[int, list[str]]]:
    """`(line number, fields)` for each data line; `#` starts a comment when `comments` is set."""
    for number, raw in enumerate(text.splitlines(), start=1):
        body = raw.split("#", 1)[0] if comments else raw
        if body.strip():
            fields = [field.strip() for field in body.split(";")]
            if len(fields) < 2:
                raise UcdError(f"{name}:{number}: expected at least two fields")
            yield number, fields


def code_point(name: str, number: int, text: str) -> int:
    """A hexadecimal code point of the file, below U+110000."""
    if not _CODE_POINT.fullmatch(text):
        raise UcdError(f"{name}:{number}: expected a code point")
    value = int(text, 16)
    if value >= CODE_POINTS:
        raise UcdError(f"{name}:{number}: a code point above U+10FFFF")
    return value


def span(name: str, number: int, text: str) -> tuple[int, int]:
    """`A` or `A..B` as an inclusive `(lo, hi)`."""
    first, dots, last = text.partition("..")
    lo = code_point(name, number, first)
    hi = code_point(name, number, last) if dots else lo
    if hi < lo:
        raise UcdError(f"{name}:{number}: a range that runs backwards")
    return lo, hi
