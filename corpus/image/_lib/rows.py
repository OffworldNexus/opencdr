"""Ledger rows each image entry proves: pure data and one lookup.

A Ref names a curated row of docs/testing/CVE-COVERAGE.md. The rule table below is read top to
bottom and the first rule whose family, format and name match decides. Every rule lists the
entry names it covers (a CVE rule lists its CVE id as a prefix), so an entry nobody named
raises LookupError: a new entry stays unmapped until someone maps it on purpose. A Ref starting
with "@" is one row per format, looked up in PER_FORMAT. A verified CVE entry maps to its CVE
row and a class entry to a `class-*` row of its format (an analogue of a CVE never covers the CVE
row). Class entries of the identify family are the exception: they prove X04, which has no per-format class row. A second Ref is added only when the entry truthfully proves both. The mapping note in
docs/research/2026-12-05-image-cve-sources.md lists the near fits. Ref names are validated only by
`make cve` (scripts/cve_ledger.py) against docs/testing/CVE-COVERAGE.md; this module only resolves them.

Rule syntax, one rule per logical line (a line that starts with a space continues the
previous one): `family format => Ref Ref : name name ...`. The format is a token or "*"; a name
is the slug without "class-<family>-" and without the leading "<format>-" (a CVE slug is the
whole slug). A name ending in "*" is a prefix match and is used only for a CVE id such as
`CVE-2004-0200*`; a bare "*" is not allowed.

Who can loosen what: the manifests' `rows`, `scaffold.py` and `regen_check.py` all derive from
this table, so editing it and regenerating passes regen_check. Only the ledger's own identity,
source and variant checks stay independent of it. Review a change to this table like a change to
an `expect`: it decides which curated row an entry is allowed to prove.
"""

from __future__ import annotations

from collections.abc import Iterable

from .core import Variant

PER_FORMAT: dict[str, dict[str, str]] = {
    "trunc": {
        "png": "P07",
        "jpeg": "J13",
        "gif": "G10",
        "webp": "W08",
        "bmp": "B07",
        "tiff": "T15",
    },
    "trailing": {
        "png": "P08",
        "apng": "A09",
        "jpeg": "J14",
        "gif": "G11",
        "webp": "W09",
        "bmp": "B08",
        "tiff": "T17",
    },
    "ext": {
        "png": "P11",
        "apng": "A10",
        "jpeg": "J18",
        "gif": "G13",
        "webp": "W11",
        "bmp": "B09",
        "tiff": "T19",
    },
    "act": {"png": "P10", "jpeg": "J15", "gif": "G12", "webp": "W10", "tiff": "T18"},
}

_RULES_TEXT = """
cve * => J01 : CVE-2004-0200*
cve * => T28 : CVE-2006-3459*
cve * => J02 : CVE-2012-2806*
cve * => P02 : CVE-2014-9495*
cve * => P28 : CVE-2015-0973*
cve * => G06 : CVE-2015-7555*
cve * => P16 : CVE-2015-8126*
cve * => T26 : CVE-2016-3622*
cve * => T27 : CVE-2021-25289*
cve * => X01 : CVE-2016-3714*
cve * => A04 : CVE-2017-6961* CVE-2017-6962*
cve * => G02 : CVE-2018-11490*
cve * => B15 : CVE-2018-1152*
cve * => P21 : CVE-2018-13785*
cve * => B05 : CVE-2018-14498*
cve * => T08 : CVE-2018-5784*
cve * => G05 : CVE-2019-15133*
cve * => G07 : CVE-2022-45198*
cve * => W01 : CVE-2023-4863*
cve * => A01 : CVE-2026-112399*
cve * => A03 : CVE-2026-42169*
truncation webp => W08 W04 : riff-size-exceeds-file
truncation * => @trunc : after-dib after-palette-gap-partial dib-partial dib-size-partial file-header-only
    file-header-partial last-row-short one-byte palette-partial pixels-half pixels-missing
    after-comment after-descriptor after-gct comment-partial descriptor-partial gce-partial
    gct-partial header-only header-partial lsd-only lsd-partial lzw-no-terminator
    lzw-subblock-partial min-code-size-only no-trailer after-com after-sof-no-dht
    app0-data-partial com-data-partial dht-partial dqt-partial eoi-partial ff-after-soi
    marker-without-length scan-complete-no-eoi scan-data-partial sof-partial soi-only
    sos-header-partial sos-no-scan-data idat-complete-no-iend idat-crc-missing
    idat-data-partial idat-empty idat-header-partial idat-missing iend-crc-missing
    iend-partial ihdr-data-partial ihdr-length-partial ihdr-only rows-missing signature-only
    signature-partial text-data-partial zlib-cut-mid-block zlib-header-only
    ifd-count-partial ifd-entries-partial ifd-next-offset-missing strip-half strip-missing
    strip-one-byte-short values-partial after-vp8x chunk-header-partial exif-partial
    no-final-pad-byte riff-header-only riff-partial vp8l-data-partial vp8l-header-partial
    vp8l-signature-only vp8x-partial
lying-header png => P21 P05 : width-2pow31-minus-1
lying-header png => P05 : dims-65535-tiny-data
lying-header png => P21 : area-wraps-u32 area-wraps-u64 both-zero height-2pow31 height-zero
    rgba-row-bytes-wrap-u32 rgb-row-bytes-wrap-u32 width-2pow31 width-zero width-u32-max
lying-header png => P23 : one-by-one-with-64-bytes idat-extra-rows
lying-header png => P27 : chunk-length-plus-12-wraps chunk-length-u32-max idat-length-exceeds-file ihdr-length-12
    ihdr-length-5
lying-header png => P18 : idat-crc-wrong ihdr-crc-wrong filter-method-1 filter-type-255 filter-type-7
lying-header png => P17 : colour-type-1 colour-type-5 depth16-with-palette depth-invalid compression-method-1
    interlace-method-2
lying-header png => P22 : plte-beyond-bit-depth
lying-header png => P22 : palette-image-without-plte plte-257-entries plte-in-greyscale
    plte-length-not-multiple-of-3 trns-longer-than-palette idat-index-beyond-palette
lying-header png => P24 : zlib-adler-wrong zlib-header-check-bits zlib-preset-dictionary
lying-header jpeg => J04 : dht-counts-exceed-payload
lying-header jpeg => J05 : dht-class-3 dht-table-id-7 sof-quant-selector-9 sos-undefined-huffman-table
lying-header jpeg => J26 : segment-length-1
lying-header jpeg => J26 : dqt-length-short segment-length-0xffff
lying-header jpeg => J06 : dri-interval-one-without-rst
lying-header jpeg => J23 : scan-unstuffed-ff
lying-header jpeg => J09 : sof3-lossless sof5-hierarchical sof9-arithmetic-coding
lying-header jpeg => J11 J10 : sof-65535x65535-gray sof-65535x65535-rgb-444-sampling-4x4
lying-header jpeg => J10 : sof-both-zero sof-height-zero-no-dnl sof-one-by-one-with-32x32-scan
    sof-width-65535-height-1 sof-width-zero
lying-header jpeg => J24 : sof-components-255-declared sos-components-five
lying-header jpeg => J24 : sof-components-four
lying-header jpeg => J24 : sof-precision-12
lying-header jpeg => J24 : sof-components-zero sof-duplicate-component-ids sos-components-zero
    sos-unknown-component-id sof-sampling-15x15 sof-sampling-5x5 sof-sampling-zero
    sof-precision-0 sof-precision-16 sos-spectral-selection-reversed
    sos-successive-approximation-15
lying-header gif => G03 : lzw-code-beyond-table
lying-header gif => G03 : lzw-early-eoi lzw-first-code-not-clear lzw-too-many-pixels min-code-size-0
    min-code-size-1 min-code-size-13 min-code-size-255
lying-header gif => G06 : app-extension-size-0 gce-block-size-255 plain-text-extension-lie unknown-extension-label
    subblock-length-over-file frame-offset-65535 frame-wider-than-screen
lying-header gif => G04 : colour-table-256-flag-no-bytes local-table-flag-no-bytes no-colour-table-at-all
    indices-beyond-palette transparent-index-beyond-palette
lying-header gif => G18 : disposal-method-7 interlaced-one-row signature-gif87a-with-extensions signature-gif99z
    signature-truncated-gif8
lying-header gif => G08 : frame-65535x65535-in-4x4-screen screen-65535x65535
lying-header gif => G21 : frame-height-zero frame-width-zero screen-height-zero screen-width-zero
lying-header webp => W16 : alph-without-vp8 first-chunk-is-exif flags-say-icc-no-iccp vp8x-reserved-bits-set
lying-header webp => W04 : chunk-size-odd-no-pad chunk-size-plus-8-wraps chunk-size-u32-max chunk-size-zero
    riff-size-below-chunks riff-size-odd riff-size-u32-max riff-size-zero
    vp8x-canvas-larger-than-image vp8x-canvas-smaller-than-image
lying-header webp => W05 : vp8-16383x16383-no-data vp8l-16384x16384 vp8x-canvas-2pow24-square
lying-header webp => W17 : vp8-bad-start-code vp8-first-partition-exceeds-chunk vp8l-cache-bits-12
    vp8l-same-transform-twice vp8l-signature-0x2e vp8l-version-1 vp8-width-zero
    vp8l-width-1-height-16384
lying-header bmp => B15 : area-wraps-u32-32bpp row-bytes-wrap-24bpp
lying-header bmp => B15 : width-int-max
lying-header bmp => B15 : height-int-max height-int-min height-zero width-int-min width-negative width-zero
lying-header bmp => B16 : bi-png-with-garbage bitfields-masks-overlap bitfields-masks-zero bpp-33 bpp-3 bpp-65535
    bpp-zero colours-used-0-at-24bpp-with-palette compression-99 planes-2 planes-zero
    rle4-compression-with-8bpp rle8-compression-with-4bpp
lying-header bmp => B05 : colours-used-256-palette-missing colours-used-300-of-8bpp colours-used-u32-max
lying-header bmp => B04 : dib-size-41 dib-size-one dib-size-u32-max dib-size-zero file-size-u32-max file-size-zero
    image-size-smaller-than-pixels image-size-u32-max pixel-offset-inside-header
    pixel-offset-past-file pixel-offset-u32-max pixel-offset-zero
lying-header tiff => T13 : tile-count-huge
lying-header tiff => T10 : area-wraps-u32 height-u32-max height-zero width-u32-max width-zero rows-per-strip-0
    rows-per-strip-u32-max samples-per-pixel-0 samples-per-pixel-65535 ycbcr-subsampling-0-0
    dims-65535-tiny-strip
lying-header tiff => T14 : bigtiff-offset-size-lie magic-43-with-classic-body
lying-header tiff => T22 C01 : orientation-99
lying-header tiff => T22 : bits-per-sample-0 bits-per-sample-17 bits-per-sample-65535 compression-0xffff
    photometric-99 planar-config-9 tag-type-0 tag-type-99 tile-and-strip-both
lying-header tiff => T02 : ifd-entry-count-0xffff tag-count-u32-max
lying-header tiff => T23 : subifd-pointer-past-file tag-offset-past-file
lying-header tiff => T23 : ifd-entry-count-zero ifd-offset-inside-header ifd-offset-past-file ifd-offset-u32-max
    ifd-offset-zero
lying-header tiff => T13 : strip-byte-count-u32-max strip-byte-count-zero strip-offset-past-eof
    strip-offset-plus-count-wraps
bomb png => P05 : flood-100000x100000-short-stream flood-interlaced-65535
bomb png => P14 : iccp-512mib
bomb png => P04 : idat-1gib-zeros
bomb png => P25 : idat-empty-chunk-flood-50000
bomb png => P04 P23 : idat-expands-past-header
bomb png => M13 : text-chunk-1mib
bomb png => M13 P25 : text-chunk-flood-20000
bomb png => P26 : ztxt-256mib
bomb gif => M13 : comment-flood-10000
bomb gif => G19 : extension-flood-100000
bomb gif => G09 G08 : frame-canvas-flood-1000
bomb gif => G09 : frame-flood-100000 infinite-loop-zero-delay local-palette-flood-500
bomb gif => G20 : lzw-zero-1gpix lzw-zero-past-frame
bomb jpeg => J25 : app15-flood-100000 dqt-redefinition-flood-5000 ff-fill-flood-100000
    rst-marker-flood-100000
bomb jpeg => J25 M13 : comment-flood-1mib
bomb jpeg => J12 : progressive-scan-flood-20000
bomb tiff => T12 : deflate-strip-256mib
bomb tiff => T24 : exif-ifd-self ifd-next-self ifd-two-cycle subifds-self
bomb tiff => T10 : flood-100000x100000-short-strip
bomb tiff => T16 T25 : ifd-chain-flood-100000
bomb tiff => T25 : ifd-entries-65535-real
bomb tiff => T11 : packbits-strip-64mib
bomb webp => W07 : anim-frames-flood-100000 anim-loop-forever-zero-duration
bomb webp => W07 W05 : anim-full-canvas-frames-1000
bomb webp => W19 : anmf-nested-depth-64 riff-nested-depth-64
bomb webp => M13 : exif-chunk-flood-20000
bomb webp => W13 : exif-ifd-loop
bomb webp => W14 : iccp-1mib
animation apng => A05 : actl-after-idat duplicate-actl default-image-not-in-animation fdat-before-fctl
    idat-after-fdat fdat-length-2 chunk-after-iend two-fctl-in-a-row
animation apng => A03 : fctl-sequence-duplicate fctl-sequence-out-of-order blend-op-9 dispose-op-7
    delay-denominator-zero fctl-offset-beyond-canvas fctl-offset-wraps-u32 fctl-size-u32-max
    fctl-zero-size fdat-fewer-rows frames-declared-1-present-2 frames-declared-zero
animation apng => A02 : fctl-chain-20000-without-data frames-declared-u32-max frames-flood-20000-real
    plays-u32-max-zero-delay
animation apng => A02 A03 : frames-declared-100000-present-2
animation apng => A02 : frames-flood-full-canvas-1000
animation apng => A07 : fdat-256mib-zeros
animation apng => A08 : fdat-deflate-oversubscribed
animation apng => A06 : truncated-after-default-frame truncated-in-actl truncated-in-fdat
    truncated-in-first-fctl truncated-no-iend
prefix-code webp => W20 : green-all-lengths-15 green-all-lengths-zero green-alphabet-with-cache-2328-all-len12
    green-complete-deep-chain green-incomplete-two-len2 green-oversubscribed-len1
    green-oversubscribed-len2
huffman-table jpeg => J04 : dht-all-ones-code dht-counts-sum-510 dht-incomplete-single-len8 dht-oversubscribed-len1
    dht-oversubscribed-len1-plus-255-len8 dht-oversubscribed-len2
lzw-table gif => G03 : codes-exceed-table-capacity
deflate png => P24 : hlit-288 oversubscribed-code-length-code
deflate png => P24 : distance-beyond-history reserved-block-type stored-nlen-mismatch
deflate tiff => T12 : hlit-288 oversubscribed-code-length-code
chunk-structure png => P13 : exif-ifd-loop
chunk-structure png => P13 C02 : exif-ifd-offset-past-end
chunk-structure png => P27 : phys-time-lie sbit-gama-chrm-lie
chunk-structure png => P19 : chunk-after-iend chunk-type-with-digits duplicate-iend duplicate-ihdr duplicate-plte
    idat-after-iend idat-not-contiguous ihdr-not-first plte-after-idat
    unknown-ancillary-chunk unknown-critical-chunk
chunk-structure webp => W18 : anmf-duration-max anmf-frame-size-differs-from-image anmf-offset-beyond-canvas
    anmf-size-exceeds-canvas
chunk-structure webp => W05 : canvas-width-height-product-2pow48
chunk-structure webp => W04 : unknown-chunk-huge-size
chunk-structure webp => W16 : anim-flag-without-anim-chunk anim-without-frames anmf-without-animation-flag
    duplicate-vp8l duplicate-vp8x vp8x-after-image
block-structure gif => G19 G11 : image-in-comment trailer-twice
block-structure gif => G19 : dangling-gce-at-end descriptor-repeated frame-before-extensions netscape-extension-twice
    plain-text-grid-zero signature-twice subblock-chain-100000 trailer-inside-lzw-data
segment-structure jpeg => J08 : adobe-transform-9
segment-structure jpeg => C02 : exif-entry-count-0xffff
segment-structure jpeg => C02 : exif-ifd-offset-past-end
segment-structure jpeg => J27 : exif-ifd-loop
segment-structure jpeg => J16 : icc-chunk-sequence-lie icc-profile-size-u32-max icc-tag-count-u32-max
segment-structure jpeg => J15 : iptc-caption-canary
segment-structure jpeg => J19 : jfif-thumbnail-255x255-no-data nested-jpeg-in-app1-depth-32
segment-structure jpeg => J21 : mpf-offset-beyond-file
segment-structure jpeg => J23 : duplicate-sof-different-dims duplicate-soi eoi-before-sos no-soi
    second-scan-after-baseline sof-after-scan-different-dims sos-before-sof
structure bmp => B06 : flood-24bpp-32768x32768 flood-8bpp-65535x65535
structure bmp => B17 : os2-array-chain-back-to-zero os2-array-next-past-file
structure bmp => B18 B03 : rle8-bomb-16384x16384
structure bmp => B03 : rle4-delta-beyond-image rle8-absolute-run-exceeds-row rle8-absolute-run-truncated
    rle8-delta-beyond-image rle8-no-end-of-bitmap rle8-run-exceeds-row rle8-top-down
structure bmp => B08 : signature-twice
structure bmp => B10 : v5-profile-offset-past-file v5-profile-overlaps-header v5-profile-size-u32-max
polyglot * => C03 : prefix-pdf-header prefix-zip-local-header
polyglot * => @trailing : trailing-pdf trailing-zip trailing-html-script trailing-padding-256kib
    trailing-same-image trailing-shell-comment
metadata-injection bmp => B19 : bidi-override html-script invalid-utf8 newline-log-injection nul-truncation
    terminal-escape
metadata-injection * => M05 : bidi-override
metadata-injection * => M06 @act : html-script
metadata-injection * => M01 : invalid-utf8 overlong-utf8
metadata-injection * => M03 : newline-log-injection crlf-header-injection
metadata-injection * => M02 : nul-truncation
metadata-injection * => M04 : terminal-escape
metadata-injection * => M18 : format-string sql-meta template-lookup
metadata-structure png => M16 : itxt-bad-compression-method text-keyword-80-bytes text-keyword-control-chars
    text-keyword-empty text-keyword-nul-split text-without-separator
external-reference * => L01 : billion-laughs
external-reference * => @ext L04 : stylesheet-pi
external-reference * => @ext : url xxe-file unc v5-linked-profile-http-url v5-linked-profile-local-path
    v5-linked-profile-posix-path v5-linked-profile-traversal v5-linked-profile-unc file-path
    https-remote-resource xinclude xxe-http
positive-path webp => W21 : class-webp-odd-dimension-edge
identify jp2 => X04 : signature-box-jp2 signature-box-jpx signature-box-jpm signature-box-jph
    signature-box-only signature-box-truncated-11-bytes jp2-brand-in-ftyp-at-offset-4
identify j2k => X04 : codestream-soc-siz codestream-soc-then-eoc codestream-cod-before-siz
identify cr2 => X04 : tiff-header-cr-marker precedence-over-valid-tiff
identify cr3 => X04 : ftyp-crx-major ftyp-crx-compatible-only ftyp-crx-and-mif1
identify crw => X04 : ciff-heapccdr
identify orf => X04 : iiro-little-endian iirs-little-endian mmor-big-endian
identify rw2 => X04 : iiu-panasonic-banner
identify raf => X04 : fujifilm-ccd-raw
identify mrw => X04 : mrm-prd-block
identify x3f => X04 : fovb-empty-directory
identify svg => X04 : bare-root utf8-bom-then-root leading-whitespace-then-root xml-declaration-then-root
    declaration-generator-comment-then-root doctype-svg-then-root doctype-svg-internal-subset-then-root
    prefixed-root-svg-colon xml-stylesheet-prologue-before-root uppercase-root-name root-name-svgx
    html-page-holding-an-svg
"""


def _parse(text: str) -> tuple[tuple[str, str, tuple[str, ...], tuple[str, ...]], ...]:
    logical: list[str] = []
    for line in text.strip("\n").split("\n"):
        if line.startswith(" ") and logical:
            logical[-1] += " " + line.strip()
        else:
            logical.append(line)
    out = []
    for rule in logical:
        try:
            head, names = rule.split(" : ")
            left, refs = head.split(" => ")
            family, fmt = left.split()
        except ValueError as error:
            raise ValueError(f"malformed rule in _lib/rows.py: {rule!r}") from error
        out.append((family, fmt, tuple(names.split()), tuple(refs.split())))
    return tuple(out)


RULES = _parse(_RULES_TEXT)


def _matches(names: tuple[str, ...], name: str) -> bool:
    for pat in names:
        if (
            pat == "*"
            or pat == name
            or (pat.endswith("*") and name.startswith(pat[:-1]))
        ):
            return True
    return False


def rows_for(slug: str, fmt: str, family: str) -> list[str]:
    """The Refs the entry proves; LookupError for an entry no rule covers."""
    fmt = fmt.lower()
    name = slug
    if family != "cve":
        name = slug.removeprefix(f"class-{family}-").removeprefix(f"{fmt}-")
    for fam, rule_fmt, names, refs in RULES:
        if fam != family or rule_fmt not in ("*", fmt) or not _matches(names, name):
            continue
        out: list[str] = []
        for ref in refs:
            if ref.startswith("@"):
                table = PER_FORMAT[ref[1:]]
                if fmt not in table:
                    raise LookupError(f"{slug}: no {ref} row for format {fmt}")
                ref = table[fmt]
            if ref not in out:
                out.append(ref)
        return out
    raise LookupError(f"{slug}: no rule for family {family}, format {fmt}")


def unmapped(variants: Iterable[Variant]) -> dict[str, str]:
    """Slug -> message for every variant that no rule covers; empty when every entry resolves.

    scaffold.py and regen_check.py both refuse unmapped entries through this one function.
    """
    bad: dict[str, str] = {}
    for v in variants:
        try:
            rows_for(v.slug, v.fmt, v.family)
        except LookupError as error:
            bad[v.slug] = str(error)
    return bad
