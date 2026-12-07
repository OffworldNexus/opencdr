"""Batch oracle of the TIFF writer tests: independent readers check every page of every file the tests wrote.

Run by the Rust tests as `uv run --no-project --with tifffile --with numpy --with pillow readers.py <manifest>`. The
manifest is tab-separated, one `T` line per TIFF and one `P` line per page of it:

    T<TAB><tiff path>
    P<TAB><expected raw path><TAB><width><TAB><height><TAB><channels><TAB><bits><TAB><pillow 0|1>

Every page is read with tifffile, which keeps 16-bit samples exact for every layout. Pillow checks the pages marked `1`:
8-bit layouts and 16-bit gray, the ones Pillow reads exactly (it reduces 16-bit RGB, RGBA and gray-alpha to 8 bits, so it
is no oracle for them). The expected samples are the little-endian bytes the IR held, so a page matches only if the
writer copied its rows unchanged.

Prints `OK files=<n> pages=<n> pillow=<n>` and exits 0 when every check passes; otherwise it prints each failure and
exits 1. An empty manifest is a failure, never a pass.
"""

import sys

import numpy as np
import tifffile
from PIL import Image


def expected(raw_path, width, height, channels, bits):
    """The expected samples of one page, shaped as tifffile and Pillow shape them."""
    dtype = np.dtype("<u2") if bits == 16 else np.dtype("u1")
    with open(raw_path, "rb") as handle:
        samples = np.frombuffer(handle.read(), dtype=dtype)
    shape = (height, width) if channels == 1 else (height, width, channels)
    return samples.reshape(shape), dtype


def same(got, want, dtype):
    """Whether the decoded page is the expected page, sample for sample and in shape."""
    got = np.asarray(got)
    if got.shape != want.shape:
        return False
    return bool(np.array_equal(got.astype(dtype), want))


def load_manifest(path):
    """The groups of the manifest: each TIFF path with its page expectations."""
    groups = []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.rstrip("\n")
            if not line:
                continue
            fields = line.split("\t")
            if fields[0] == "T":
                groups.append((fields[1], []))
            elif fields[0] == "P":
                raw, width, height, channels, bits, pillow = fields[1:7]
                page = (
                    raw,
                    int(width),
                    int(height),
                    int(channels),
                    int(bits),
                    pillow == "1",
                )
                groups[-1][1].append(page)
            else:
                raise SystemExit(f"unknown manifest line: {fields[0]!r}")
    return groups


def check_tifffile(tiff_path, pages, failures):
    """Reads every page of `tiff_path` with tifffile; returns how many pages matched."""
    matched = 0
    try:
        with tifffile.TiffFile(tiff_path) as tiff:
            if len(tiff.pages) != len(pages):
                failures.append(
                    f"{tiff_path}: tifffile sees {len(tiff.pages)} pages, expected {len(pages)}"
                )
                return 0
            for index, (raw, width, height, channels, bits, _) in enumerate(pages):
                want, dtype = expected(raw, width, height, channels, bits)
                if same(tiff.pages[index].asarray(), want, dtype):
                    matched += 1
                else:
                    failures.append(
                        f"{tiff_path}: tifffile page {index} differs from the IR"
                    )
    except Exception as error:  # noqa: BLE001 - every reader failure is a finding, named and counted
        failures.append(
            f"{tiff_path}: tifffile refused the file: {type(error).__name__}: {error}"
        )
    return matched


def check_pillow(tiff_path, pages, failures):
    """Reads the pages marked for Pillow with Pillow; returns how many pages matched."""
    marked = [(index, page) for index, page in enumerate(pages) if page[5]]
    if not marked:
        return 0
    matched = 0
    try:
        with Image.open(tiff_path) as image:
            for index, (raw, width, height, channels, bits, _) in marked:
                image.seek(index)
                want, dtype = expected(raw, width, height, channels, bits)
                if same(np.asarray(image), want, dtype):
                    matched += 1
                else:
                    failures.append(
                        f"{tiff_path}: Pillow page {index} differs from the IR"
                    )
    except Exception as error:  # noqa: BLE001 - every reader failure is a finding, named and counted
        failures.append(
            f"{tiff_path}: Pillow refused the file: {type(error).__name__}: {error}"
        )
    return matched


def main(argv):
    if len(argv) != 2:
        print("usage: readers.py <manifest>", file=sys.stderr)
        return 2
    groups = load_manifest(argv[1])
    if not groups:
        print("FAIL: the manifest names no file", file=sys.stderr)
        return 1
    failures = []
    pages = 0
    pillow_pages = 0
    for tiff_path, expects in groups:
        if not expects:
            failures.append(f"{tiff_path}: the manifest names no page")
            continue
        pages += check_tifffile(tiff_path, expects, failures)
        pillow_pages += check_pillow(tiff_path, expects, failures)
    if failures:
        for failure in failures[:50]:
            print(f"FAIL: {failure}")
        if len(failures) > 50:
            print(f"FAIL: and {len(failures) - 50} more")
        return 1
    print(f"OK files={len(groups)} pages={pages} pillow={pillow_pages}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
