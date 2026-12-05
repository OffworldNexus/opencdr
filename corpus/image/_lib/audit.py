"""Expectation audit: entries whose builder says `rejected` but whose manifest says `either`.

Rule. An entry is loosened only when the input is valid per spec but over a Policy limit, or when a
specific mainstream reader behaviour that tolerates it can be named in the entry's own reason below.
A truncation, or a length or count that exceeds the file, is a structural violation: it stays
`rejected`. Entries with huge declared dimensions over a few bytes of data are truncated as well as
oversized, so they stay `rejected` too.

Every slug listed here must currently be `rejected` in its builder; a stale or unknown row fails the
build. An `expect` may later be tightened (`either` -> `rejected`/`disarmed`) once the pipeline's
behaviour is known, never loosened further.
"""

from __future__ import annotations

from dataclasses import replace

from .core import Variant

# slugs without the `class-` prefix; CVE slugs are written in full. One reason per entry.
REASONS: dict[str, str] = {
    "lying-header-png-trns-longer-than-palette": "libpng reports an oversized tRNS as a benign error and skips the chunk, so the image still decodes",
    "lying-header-jpeg-sof-precision-12": "libjpeg-turbo 3.0 decodes 12-bit sample precision, so only a Policy depth limit refuses it",
    "huffman-table-jpeg-dht-all-ones-code": "libjpeg's table builder checks only for code overflow and does not enforce the reserved all-ones code",
    "huffman-table-jpeg-dht-incomplete-single-len8": "libjpeg builds incomplete Huffman tables without error and flags only an undefined code met while decoding",
    "prefix-code-webp-green-complete-deep-chain": "a valid complete prefix code over a valid image, so only a Policy limit can refuse it",
    "animation-apng-blend-op-9": "browser PNG decoders drop an animation whose fcTL blend_op is unknown and show the static default image",
    "animation-apng-dispose-op-7": "browser PNG decoders drop an animation whose fcTL dispose_op is unknown and show the static default image",
    "animation-apng-fctl-offset-beyond-canvas": "browser PNG decoders drop a frame placed outside the canvas and show the static default image",
    "animation-apng-fctl-offset-wraps-u32": "browser PNG decoders drop a frame whose offset plus width overflows and show the static default image",
    "animation-apng-fctl-sequence-duplicate": "browser PNG decoders stop at a repeated sequence number and show the static default image",
    "animation-apng-fctl-sequence-out-of-order": "browser PNG decoders stop at an out-of-order sequence number and show the static default image",
    "animation-apng-fctl-size-u32-max": "browser PNG decoders drop a frame larger than the canvas and show the static default image",
    "animation-apng-fctl-zero-size": "browser PNG decoders drop a zero-size frame and show the static default image",
    "animation-apng-fdat-before-fctl": "browser PNG decoders ignore frame data that no fcTL announced and show the static default image",
    "animation-apng-fdat-deflate-oversubscribed": "browser PNG decoders drop a frame whose deflate stream fails and show the static default image",
    "animation-apng-fdat-length-2": "browser PNG decoders drop an fdAT too short for its sequence number and show the static default image",
    "animation-apng-idat-after-fdat": "browser PNG decoders ignore an IDAT after frame data and show the static default image",
    "CVE-2026-42169-apng-fctl-wider-than-ihdr": "browser PNG decoders drop a frame wider than the canvas and show the static default image",
}  # fmt: skip


def full_slug(short: str) -> str:
    return short if short.startswith("CVE-") else f"class-{short}"


def apply(variants: list[Variant]) -> list[Variant]:
    """Return the variants with the audited ones set to `either`; fail on a stale or unknown row."""
    reasons = {full_slug(s): why for s, why in REASONS.items()}
    known = {v.slug: v for v in variants}
    for slug in reasons:
        if slug not in known:
            raise ValueError(f"audit row for unknown entry {slug}")
        if known[slug].expect != "rejected":
            raise ValueError(
                f"audit row for {slug}, which is {known[slug].expect}, not rejected"
            )
    return [replace(v, expect="either") if v.slug in reasons else v for v in variants]
