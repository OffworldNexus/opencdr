"""The typed refusal each identify entry must get (design images-ir.md section 4.3, scripts/cve_expect_code.py).

Every identify entry is refused before a decoder exists. Applying the three precedence groups to the
entry's first 256 bytes (first match wins) gives either a named format, `unsupported-format` with that
`input_format`, or no match, `unknown-format`. The value here is the design's input-format name, or
`None` for a near miss that matches no rule. The identify guest's own table
(crates/opencdr-guest-identify/tests/img_11_identify_recognised.rs) agrees with every row.

Every identify entry has a row; a slug without one raises, so a new variant cannot ship unclassified.
One row is `UNTYPED` on purpose: `class-identify-orf-iirs-little-endian` starts with the bytes
`49 49 52 53`, while the design's ORF rule names `49 49 53 52` (`IISR`); under the design that file
matches no rule, which contradicts its title ("named orf"), so it asserts no code until #286 settles it.
"""

from __future__ import annotations

UNTYPED = "untyped"  # the row asserts no typed code (a sentinel, not an input format)

CODES: dict[str, str | None] = {
    # JPEG 2000: the signature box (any brand) or SOC then SIZ at offset 0.
    "class-identify-jp2-signature-box-jp2": "jpeg2000",
    "class-identify-jp2-signature-box-jpx": "jpeg2000",
    "class-identify-jp2-signature-box-jpm": "jpeg2000",
    "class-identify-jp2-signature-box-jph": "jpeg2000",
    "class-identify-jp2-signature-box-only": "jpeg2000",
    "class-identify-j2k-codestream-soc-siz": "jpeg2000",
    # JPEG 2000 near misses: no signature, a brand in an ftyp box, SIZ not second.
    "class-identify-jp2-signature-box-truncated-11-bytes": None,
    "class-identify-jp2-jp2-brand-in-ftyp-at-offset-4": None,
    "class-identify-j2k-codestream-soc-then-eoc": None,
    "class-identify-j2k-codestream-cod-before-siz": None,
    # Vendor RAW magics (group 1; CR2 before TIFF) and CR3 (group 2, cr3 before heif).
    "class-identify-cr2-tiff-header-cr-marker": "cr2",
    "class-identify-cr2-precedence-over-valid-tiff": "cr2",
    "class-identify-crw-ciff-heapccdr": "crw",
    "class-identify-cr3-ftyp-crx-major": "cr3",
    "class-identify-cr3-ftyp-crx-compatible-only": "cr3",
    "class-identify-cr3-ftyp-crx-and-mif1": "cr3",
    "class-identify-orf-iirs-little-endian": UNTYPED,  # waits on #286
    "class-identify-orf-iiro-little-endian": "orf",
    "class-identify-orf-mmor-big-endian": "orf",
    "class-identify-rw2-iiu-panasonic-banner": "rw2",
    "class-identify-raf-fujifilm-ccd-raw": "raf",
    "class-identify-mrw-mrm-prd-block": "mrw",
    "class-identify-x3f-fovb-empty-directory": "x3f",
    # SVG prologue rule (group 3): matches, then near misses.
    "class-identify-svg-bare-root": "svg",
    "class-identify-svg-utf8-bom-then-root": "svg",
    "class-identify-svg-leading-whitespace-then-root": "svg",
    "class-identify-svg-xml-declaration-then-root": "svg",
    "class-identify-svg-declaration-generator-comment-then-root": "svg",
    "class-identify-svg-doctype-svg-then-root": "svg",
    "class-identify-svg-doctype-svg-internal-subset-then-root": "svg",
    "class-identify-svg-prefixed-root-svg-colon": "svg",
    "class-identify-svg-xml-stylesheet-prologue-before-root": None,
    "class-identify-svg-uppercase-root-name": None,
    "class-identify-svg-root-name-svgx": None,
    "class-identify-svg-html-page-holding-an-svg": None,
}

UNSUPPORTED = "unsupported-format"
UNKNOWN = "unknown-format"


def typed_code(slug: str) -> dict[str, str]:
    """The `expect_code` / `expect_input_format` Variant fields of `slug`; empty for an `UNTYPED` row.

    Raises KeyError naming the slug when it has no row.
    """
    if slug not in CODES:
        raise KeyError(f"identify entry {slug} has no row in identify_codes.CODES")
    name = CODES[slug]
    if name == UNTYPED:
        return {}
    if name is None:
        return {"expect_code": UNKNOWN}
    return {"expect_code": UNSUPPORTED, "expect_input_format": name}
