"""Inert identify entries for the SVG prologue rule (design images-ir.md section 4.3, group 3).

The rule is a bounded token scan over the first 256 bytes: skip one UTF-8 BOM, then XML whitespace,
`<?xml ...?>` declarations and `<!-- ... -->` comments; the next token decides (`<svg` followed by
whitespace, `>`, `/` or `:`; or `<!DOCTYPE` then `svg`). Anything else is no match. No XML is parsed.

Every file here is a one-pixel vector document with no script, no linked style sheet, no entity and no
external reference; the canary sits in a comment. The namespace name is the only URL. One entry holds an
xml-stylesheet instruction with no href: the scan does not skip it, so no rule matches and nothing is
fetched. A match is refused as `unsupported-format` naming svg; a near miss is `unknown-format`. Both are
refusals. The 256-byte prologue case is owned by another issue and is not built here.
"""

from __future__ import annotations

from .core import Variant
from .identify import Build, entry

NS = b'xmlns="http://www.w3.org/2000/svg"'
BOM = b"\xef\xbb\xbf"
XML_DECL = b'<?xml version="1.0" encoding="UTF-8"?>\n'


def root(canary: bytes, tag: bytes = b"svg", attrs: bytes = NS) -> bytes:
    body = b"<!-- " + canary + b" -->"
    return (
        b"<"
        + tag
        + b" "
        + attrs
        + b' width="1" height="1">'
        + body
        + b"</"
        + tag
        + b">\n"
    )


def prefixed(prefix: bytes, build: Build) -> Build:
    return lambda c: prefix + build(c)


def variants() -> list[Variant]:
    return [
        entry(
            "svg",
            "bare-root",
            "SVG: the document starts with the svg root element; named svg, refused",
            root,
        ),
        entry(
            "svg",
            "utf8-bom-then-root",
            "SVG: UTF-8 byte order mark, then the svg root; the BOM is skipped, named svg",
            prefixed(BOM, root),
        ),
        entry(
            "svg",
            "leading-whitespace-then-root",
            "SVG: blank lines and a tab, then the svg root; whitespace is skipped, named svg",
            prefixed(b"\n\n\t  ", root),
        ),
        entry(
            "svg",
            "xml-declaration-then-root",
            "SVG: an XML declaration, then the svg root; named svg",
            prefixed(XML_DECL, root),
        ),
        entry(
            "svg",
            "declaration-generator-comment-then-root",
            "SVG: an XML declaration and an editor generator comment, then the svg root; both are skipped, named svg",
            prefixed(
                XML_DECL + b"<!-- Generator: inert fixture editor 1.0 -->\n", root
            ),
        ),
        entry(
            "svg",
            "doctype-svg-then-root",
            "SVG: an XML declaration and a DOCTYPE naming svg with no external identifier, then the root; named svg",
            prefixed(XML_DECL + b"<!DOCTYPE svg>\n", root),
        ),
        entry(
            "svg",
            "doctype-svg-internal-subset-then-root",
            "SVG: a DOCTYPE naming svg with an internal subset holding only a comment (no entity); named svg",
            lambda c: (
                XML_DECL + b"<!DOCTYPE svg [ <!-- " + c + b" --> ]>\n" + root(b"inert")
            ),
        ),
        entry(
            "svg",
            "prefixed-root-svg-colon",
            "SVG: the root is svg:svg with a namespace prefix, `<svg` followed by a colon; named svg",
            lambda c: root(c, b"svg:svg", b'xmlns:svg="http://www.w3.org/2000/svg"'),
        ),
        entry(
            "svg",
            "xml-stylesheet-prologue-before-root",
            "an XML declaration, an xml-stylesheet processing instruction, then an svg root: the instruction is not skipped, so no rule matches, unknown-format",
            prefixed(
                XML_DECL + b'<?xml-stylesheet type="text/css"?>\n',
                root,
            ),
        ),
        entry(
            "svg",
            "uppercase-root-name",
            "the root element is written SVG: names compare exactly and case-sensitively, so no match, unknown-format",
            lambda c: root(c, b"SVG"),
        ),
        entry(
            "svg",
            "root-name-svgx",
            "the root element is svgx: `<svg` must be followed by whitespace, `>`, `/` or a colon, so no match, unknown-format",
            lambda c: root(c, b"svgx"),
        ),
        entry(
            "svg",
            "html-page-holding-an-svg",
            "an HTML page whose body holds an svg element: the first token is html, so no match, unknown-format",
            lambda c: b"<html><body>" + root(c) + b"</body></html>\n",
        ),
    ]
