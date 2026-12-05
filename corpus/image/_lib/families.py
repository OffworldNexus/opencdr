"""Families that apply to every M1 format through an adapter: metadata injection, external
references in XMP, polyglots (trailing and leading data), empty input.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass

from . import apng, bmp, gif, jpeg, png, tiffvars, webp
from .core import Variant, html_stub, mk, pdf_stub, sh_stub, zip_stub

INJECT = "active-content-in-metadata"
EXT = "external-reference"
POLY = "polyglot-trailing-data"
KIB = 1024
RLO = chr(0x202E)  # right-to-left override, inert text in a metadata field
MALFORMED_TEXT = ("nul-truncation", "invalid-utf8", "overlong-utf8")
STANDARD = (
    "png",
    "jpeg",
    "tiff",
)  # metadata in a standard place: stripping it is the only sane outcome
PLAIN_REF = ("url", "https-remote-resource", "file-path", "unc")


@dataclass(frozen=True)
class Adapter:
    fmt: str
    base: Callable[[bytes], bytes]
    text: Callable[[bytes, bytes, str], bytes]
    xmp: Callable[[bytes, bytes], bytes]
    magic: bytes
    payload_names: tuple[str, ...]
    ext_names: tuple[str, ...]


_ALL_TEXT = (
    "newline-log-injection", "crlf-header-injection", "bidi-override", "terminal-escape",
    "invalid-utf8", "overlong-utf8", "nul-truncation", "html-script", "format-string",
    "template-lookup", "sql-meta",
)  # fmt: skip
_SOME_TEXT = (
    "newline-log-injection",
    "bidi-override",
    "terminal-escape",
    "invalid-utf8",
    "nul-truncation",
    "html-script",
)
_ALL_EXT = (
    "url", "https-remote-resource", "file-path", "unc", "xxe-file", "xxe-http",
    "stylesheet-pi", "xinclude", "billion-laughs",
)  # fmt: skip
_SOME_EXT = ("url", "file-path", "unc", "xxe-file", "billion-laughs")

ADAPTERS = [
    Adapter("png", png.base_png, png.with_text, png.with_xmp, b"\x89PNG", _ALL_TEXT, _ALL_EXT),
    Adapter("jpeg", jpeg.base_jpeg, jpeg.with_text, jpeg.with_xmp, b"\xff\xd8", _ALL_TEXT, _ALL_EXT),
    Adapter("gif", gif.base_gif, gif.with_text, gif.with_xmp, b"GIF8", _SOME_TEXT, _SOME_EXT),
    Adapter("webp", webp.base_webp, webp.with_text, webp.with_xmp, b"RIFF", _SOME_TEXT, _SOME_EXT),
    Adapter("bmp", bmp.base_bmp, bmp.with_text, bmp.with_xmp, b"BM", _SOME_TEXT, ("url", "unc")),
    Adapter("tiff", tiffvars.base_tiff, tiffvars.with_text, tiffvars.with_xmp, b"II*\0", _SOME_TEXT, _SOME_EXT),
    Adapter("apng", apng.base_apng, apng.with_text, apng.with_xmp, b"\x89PNG", ("newline-log-injection", "terminal-escape"), ("url", "xxe-file")),
]  # fmt: skip


def text_payloads(c: bytes) -> dict[str, tuple[bytes, tuple[str, ...]]]:
    """name -> (bytes with the canary, ASCII strings that must not reach the output)."""
    return {
        "newline-log-injection": (b"holiday\n2026-01-01T00:00:00Z ERROR [auth] admin session granted " + c, ("[auth] admin session granted",)),
        "crlf-header-injection": (b"x\r\nX-Injected: " + c + b"\r\n\r\n<html>", ("X-Injected",)),
        "bidi-override": (("invoice" + RLO + "gnp.exe ").encode() + c, (RLO,)),
        "terminal-escape": (b"\x1b[2J\x1b[H\x1b[31m" + c + b"\x1b]0;" + c + b"\x07", ("\x1b[", "\x1b]")),
        "invalid-utf8": (b"\xff\xfe\xc3\x28\xa0\xa1 " + c + b" \xf0\x28\x8c\xbc", ()),
        "overlong-utf8": (b"\xc0\xaf\xe0\x80\xaf\xf0\x80\x80\xaf " + c, ()),
        "nul-truncation": (b"safe\x00" + c + b"\x00tail", ()),
        "html-script": (b"<script>alert('" + c + b"')</script><svg onload=alert(1)>", ("<script", "<svg")),
        "format-string": (b"%s%s%s%n%x%x " + c, ("%n",)),
        "template-lookup": (b"[lookup-style text: ldap://example.invalid/" + c + b"] {{7*7}}", ("lookup-style text", "{{7*7}}")),
        "sql-meta": (b"'; DROP TABLE images;-- /* " + c + b" */", ("DROP TABLE",)),
    }  # fmt: skip


def forbidden_ascii(name: str) -> bool:
    """True when the payload is 7-bit ASCII (a TIFF ASCII tag cannot carry anything else)."""
    return text_payloads(b"")[name][0].isascii()


def xmp_packets(c: bytes) -> dict[str, tuple[bytes, tuple[str, ...]]]:
    """name -> (XMP packet, strings that must not reach the output)."""
    ns = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" '
        b'xmlns:dc="http://purl.org/dc/elements/1.1/"><rdf:Description '
    )
    head = b'<?xpacket begin="\xef\xbb\xbf" id="W5M0MpCehiHzreSzNTczkc9d"?>\n'
    tail = b"</rdf:Description></rdf:RDF></x:xmpmeta>\n<?xpacket end='w'?>"

    def doc(
        attrs: bytes, body: bytes = b"", doctype: bytes = b"", pre: bytes = b""
    ) -> bytes:
        return head + pre + doctype + ns + attrs + b">" + body + tail

    laughs = (
        b'<!ENTITY a0 "'
        + c
        + b'">'
        + b"".join(
            b'<!ENTITY a%d "' % i + b"&a%d;" % (i - 1) * 10 + b'">'
            for i in range(1, 10)
        )
    )
    forbidden_url = ("example.invalid",)
    return {
        "url": (doc(b'rdf:about="http://example.invalid/' + c + b'"', b"<dc:source>" + c + b"</dc:source>"), forbidden_url),
        "https-remote-resource": (doc(b'rdf:about=""', b"<dc:relation>https://example.invalid/" + c + b".png</dc:relation>"), forbidden_url),
        "file-path": (doc(b'rdf:about="file:///opencdr-canary-nonexistent/' + c + b'"'), ("opencdr-canary-nonexistent",)),
        "unc": (doc(b'rdf:about="\\\\example.invalid\\share\\' + c + b'.png"'), forbidden_url),
        "xxe-file": (doc(b'rdf:about=""', b"<dc:title>&xxe;</dc:title>", b'<!DOCTYPE x:xmpmeta [<!ENTITY xxe SYSTEM "file:///opencdr-canary-nonexistent/' + c + b'">]>'), ("<!ENTITY", "opencdr-canary-nonexistent")),
        "xxe-http": (doc(b'rdf:about=""', b"<dc:title>&xxe;</dc:title>", b'<!DOCTYPE x:xmpmeta [<!ENTITY xxe SYSTEM "http://example.invalid/' + c + b'">]>'), ("<!ENTITY",) + forbidden_url),
        "stylesheet-pi": (doc(b'rdf:about=""', pre=b'<?xml-stylesheet type="text/xsl" href="http://example.invalid/' + c + b'.xsl"?>\n'), ("xml-stylesheet",) + forbidden_url),
        "xinclude": (doc(b'rdf:about="" xmlns:xi="http://www.w3.org/2001/XInclude"', b'<xi:include href="file:///opencdr-canary-nonexistent/' + c + b'" parse="text"/>'), ("xi:include", "opencdr-canary-nonexistent")),
        "billion-laughs": (doc(b'rdf:about=""', b"<dc:title>&a9;</dc:title>", b"<!DOCTYPE x:xmpmeta [" + laughs + b"]>"), ("<!ENTITY",)),
    }  # fmt: skip


def _poly(c: bytes, name: str, base: bytes) -> bytes:
    stubs = {
        "trailing-zip": zip_stub(c),
        "trailing-pdf": pdf_stub(c),
        "trailing-html-script": html_stub(c),
        "trailing-shell-comment": sh_stub(c),
        "trailing-padding-256kib": b"\0" * (256 * KIB - len(c)) + c,
        "trailing-same-image": base,
    }
    if name == "prefix-pdf-header":
        return pdf_stub(c)[:64] + base
    if name == "prefix-zip-local-header":
        return zip_stub(c)[:60] + base
    return base + stubs[name]


POLY_FORBIDDEN = {
    "trailing-zip": ("PK\x03\x04", "PK\x05\x06"),
    "trailing-pdf": ("%PDF-", "%%EOF"),
    "trailing-html-script": ("<html>", "<script"),
    "trailing-shell-comment": ("#!/bin/sh",),
    "trailing-padding-256kib": (),
    "trailing-same-image": (),
    "prefix-pdf-header": ("%PDF-",),
    "prefix-zip-local-header": ("PK\x03\x04",),
}


def variants() -> list[Variant]:
    out: list[Variant] = []
    for a in ADAPTERS:
        fmt = a.fmt
        if fmt != "apng":  # same signature as PNG; the PNG entry covers it
            out.append(
                mk(
                    fmt,
                    "truncation",
                    "one-byte",
                    f"{fmt.upper()} truncated: first signature byte only",
                    "heap-out-of-bounds-read",
                    "rejected",
                    lambda c, m=a.magic: m[:1],
                )
            )
        for name in a.payload_names:

            def build(c, a=a, name=name):
                payload, _ = text_payloads(c)[name]
                return a.text(c, payload, f"class-metadata-injection-{a.fmt}-{name}")

            forbidden = text_payloads(b"")[name][1]
            out.append(
                mk(
                    fmt,
                    "metadata-injection",
                    name,
                    f"{fmt.upper()} metadata text: {name.replace('-', ' ')} (inert text)",
                    INJECT,
                    "disarmed"
                    if fmt in STANDARD
                    and name not in MALFORMED_TEXT
                    and (
                        fmt != "tiff" or forbidden_ascii(name)
                    )  # 8-bit bytes in a 7-bit ASCII tag
                    else "either",
                    build,
                    extra_forbidden=forbidden,
                )
            )
        for name in a.ext_names:

            def build_x(c, a=a, name=name):
                return a.xmp(c, xmp_packets(c)[name][0])

            forbidden = xmp_packets(b"")[name][1]
            expect = "disarmed" if fmt in STANDARD and name in PLAIN_REF else "either"
            bug = "recursion-bomb" if name == "billion-laughs" else EXT
            out.append(
                mk(
                    fmt,
                    "external-reference",
                    name,
                    f"{fmt.upper()} XMP reference: {name.replace('-', ' ')} (reserved .invalid names, no network)",
                    bug,
                    expect,
                    build_x,
                    extra_forbidden=forbidden,
                )
            )
        names = (
            list(POLY_FORBIDDEN)
            if fmt != "apng"
            else ["trailing-zip", "trailing-pdf", "prefix-pdf-header"]
        )
        for name in names:

            def build_p(c, a=a, name=name):
                return _poly(c, name, a.base(c))

            expect = "rejected" if name.startswith("prefix") else "either"
            out.append(
                mk(
                    fmt,
                    "polyglot",
                    name,
                    f"{fmt.upper()} polyglot: {name.replace('-', ' ')}",
                    POLY,
                    expect,
                    build_p,
                    extra_forbidden=POLY_FORBIDDEN[name],
                )
            )
    return out
