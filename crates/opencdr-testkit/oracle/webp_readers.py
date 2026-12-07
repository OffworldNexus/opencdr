# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow"]
# ///
"""Batch oracle of the WebP writer tests: libwebp, through Pillow, decodes every still the tests wrote.

Run by the Rust tests as `uv run --no-project webp_readers.py <manifest>`. The manifest is tab-separated, one line per
still:

    E<TAB><webp path><TAB><width><TAB><height><TAB><channels><TAB><expected samples path>
    D<TAB><webp path><TAB><width><TAB><height>

`E` is a lossless still: libwebp must decode it, at that size, to exactly the samples the IR held (packed row by row, 8 bits
a sample). A file without alpha reads as opaque when compared as RGBA, which is the sample the IR held for an RGBA picture
whose alpha is all 255. `D` is a lossy still: libwebp must decode it at exactly that size. The lossy pixels are the Rust
tests' to check, against the source; this oracle checks that a second, independent decoder accepts the file at its size.

Prints `OK exact=<n> decoded=<n>` and exits 0 when every check passes; otherwise it prints each failure and exits 1. An
empty manifest is a failure, never a pass.
"""

import sys

from PIL import Image


def load_manifest(path):
    """The cases of the manifest, in order, as tuples tagged `E` or `D`."""
    cases = []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.rstrip("\n")
            if not line:
                continue
            fields = line.split("\t")
            if fields[0] == "E" and len(fields) == 6:
                cases.append(
                    (
                        "E",
                        fields[1],
                        int(fields[2]),
                        int(fields[3]),
                        int(fields[4]),
                        fields[5],
                    )
                )
            elif fields[0] == "D" and len(fields) == 4:
                cases.append(("D", fields[1], int(fields[2]), int(fields[3])))
            else:
                raise SystemExit(f"unknown manifest line: {fields[0]!r}")
    return cases


def check_exact(webp_path, width, height, channels, raw_path, failures):
    """Whether libwebp decodes `webp_path` to exactly the expected samples at `width` x `height`."""
    try:
        with open(raw_path, "rb") as handle:
            want = handle.read()
        with Image.open(webp_path) as image:
            image.load()
            if image.size != (width, height):
                failures.append(
                    f"{webp_path}: libwebp decodes {image.size}, expected {(width, height)}"
                )
                return False
            mode = "RGBA" if channels == 4 else "RGB"
            got = image.convert(mode).tobytes()
        if got != want:
            failures.append(f"{webp_path}: libwebp's {mode} samples differ from the IR")
            return False
        return True
    except Exception as error:  # noqa: BLE001 - every reader failure is a finding, named and counted
        failures.append(
            f"{webp_path}: libwebp refused the file: {type(error).__name__}: {error}"
        )
        return False


def check_decodes(webp_path, width, height, failures):
    """Whether libwebp decodes `webp_path` at `width` x `height`."""
    try:
        with Image.open(webp_path) as image:
            image.load()
            if image.size != (width, height):
                failures.append(
                    f"{webp_path}: libwebp decodes {image.size}, expected {(width, height)}"
                )
                return False
        return True
    except Exception as error:  # noqa: BLE001 - every reader failure is a finding, named and counted
        failures.append(
            f"{webp_path}: libwebp refused the file: {type(error).__name__}: {error}"
        )
        return False


def main(argv):
    if len(argv) != 2:
        print("usage: webp_readers.py <manifest>", file=sys.stderr)
        return 2
    cases = load_manifest(argv[1])
    if not cases:
        print("FAIL: the manifest names no still", file=sys.stderr)
        return 1
    failures = []
    exact = 0
    decoded = 0
    for case in cases:
        if case[0] == "E":
            _, webp_path, width, height, channels, raw_path = case
            exact += int(
                check_exact(webp_path, width, height, channels, raw_path, failures)
            )
        else:
            _, webp_path, width, height = case
            decoded += int(check_decodes(webp_path, width, height, failures))
    if failures:
        for failure in failures[:50]:
            print(f"FAIL: {failure}")
        if len(failures) > 50:
            print(f"FAIL: and {len(failures) - 50} more")
        return 1
    print(f"OK exact={exact} decoded={decoded}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
