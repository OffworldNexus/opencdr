# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Shape check of a wasm module (ADR-0001 decisions 6, 7, 10; ADR-0004 decision 6; #166).

    uv run --no-project scripts/wasm_check.py [--role verifier|identify|c-decoder|encoder] MODULE.wasm
    uv run --no-project scripts/wasm_check.py --self-test

Stdlib only. `parse` decodes the sections and walks every function body opcode by opcode, so a bulk
instruction cannot hide inside an immediate. It never runs the module. `policy_violations` holds the
host's load-check rules for the chosen role:

  verifier (default): no imports; exactly the four exports with their signatures; one non-shared
    32-bit memory with min == max <= 1 MiB; at most one table; no start function; no global section;
  identify: exactly one import, `opencdr.read : (i64, i64, i64) -> i64`; exactly the exports `memory`
    and `opencdr_identify : (i64) -> i32`; one non-shared 32-bit memory with max <= 1 MiB; at most one
    table; no start function; at most two mutable i32 globals (the shadow stack); data allowed.
  c-decoder (the C-backed layout, ADR-0001 decisions 2, 3 and 9): exactly the imports `opencdr.read` and
    `opencdr.write` with the decoder ABI's signatures, each once; the exports `memory` and `opencdr_decode`
    with their signature (other exports allowed, as the host allows them); one non-shared 32-bit memory; at
    most one table; no start function. Bulk memory and a datacount section are allowed: a C build emits them.

  encoder (the encoder ABI, ADR-0002 decision 7): exactly the imports `opencdr.read` and `opencdr.write` with the
    ABI's signatures, each once; the exports `memory` and `opencdr_encode : (i32, i64) -> i32` (other exports allowed);
    one non-shared 32-bit memory; at most one table; no start function. Bulk memory is allowed, as for c-decoder.

verifier, identify, c-decoder and encoder: no SIMD, atomic or unknown instruction, sections in ascending order, none
duplicated, none with trailing bytes, no unknown section id. verifier and identify also refuse bulk-memory
and table-bulk instructions, passive data or element segments, and a datacount section.

`--self-test` builds hostile and accepted modules in memory and checks each one.

Exit codes: 0 the shape holds; 1 a policy violation; 2 malformed bytes, an unreadable file or a usage
error.
"""

from __future__ import annotations

import argparse
import hashlib
import pathlib
import sys
import tempfile
from dataclasses import dataclass, field

MAGIC = b"\x00asm\x01\x00\x00\x00"
PAGE = 65536
MAX_MEMORY_BYTES = 1 << 20
MAX_TABLES = 1  # ADR-0001 decision 10: "at most one table"
MAX_MUTABLE_I32_GLOBALS = 2  # identify: the shadow-stack pointer and at most one more
ROLES = ("verifier", "identify", "c-decoder", "encoder")
I32, I64 = 0x7F, 0x7E
BLOCKTYPE_BYTES = {0x40, 0x7F, 0x7E, 0x7D, 0x7C, 0x7B, 0x70, 0x6F}
# 0xFC sub-opcodes that are bulk memory or table bulk (memory.init..table.fill), with their count of
# LEB immediates; the walk reads them so that it stays in step.
BULK_FC = {8: 2, 9: 1, 10: 2, 11: 1, 12: 2, 13: 1, 14: 2, 17: 1}
# Sections the checker decodes. 13 (tag) is refused as unhandled, and so is any id above 13.
PARSED_SECTIONS = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12}
VERIFIER_EXPORTS: dict[str, tuple[int, tuple[list[int], list[int]] | None]] = {
    "memory": (2, None),
    "opencdr_window": (0, ([], [I32])),
    "opencdr_verify_step": (0, ([I64], [I32])),
    "opencdr_verify_end": (0, ([], [I32])),
}
IDENTIFY_EXPORTS: dict[str, tuple[int, tuple[list[int], list[int]] | None]] = {
    "memory": (2, None),
    "opencdr_identify": (0, ([I64], [I32])),
}
READ_SIGNATURE = ([I64, I64, I64], [I64])
# The C-backed decoder's ABI (ADR-0001 decision 2): both imports, and the entry point with its six parameters.
C_DECODER_IMPORTS: dict[tuple[str, str], tuple[list[int], list[int]]] = {
    ("opencdr", "read"): READ_SIGNATURE,
    ("opencdr", "write"): ([I64, I64], [I64]),
}
C_DECODER_EXPORTS: dict[str, tuple[int, tuple[list[int], list[int]] | None]] = {
    "memory": (2, None),
    "opencdr_decode": (0, ([I64, I32, I32, I64, I64, I32], [I32])),
}
# The encoder ABI (ADR-0002 decision 7, the guest SDK): the same two imports as the decoder ABI, and the entry point
# `opencdr_encode(quality: i32, options: i64) -> i32`.
ENCODER_EXPORTS: dict[str, tuple[int, tuple[list[int], list[int]] | None]] = {
    "memory": (2, None),
    "opencdr_encode": (0, ([I32, I64], [I32])),
}
EXPORTS_BY_ROLE = {
    "encoder": ENCODER_EXPORTS,
    "verifier": VERIFIER_EXPORTS,
    "identify": IDENTIFY_EXPORTS,
    "c-decoder": C_DECODER_EXPORTS,
}


class Malformed(Exception):
    """The bytes are not a well-formed module of the subset this check reads."""


class Reader:
    def __init__(self, data: bytes, pos: int = 0, end: int | None = None) -> None:
        self.data = data
        self.pos = pos
        self.end = len(data) if end is None else end

    def byte(self) -> int:
        if self.pos >= self.end:
            raise Malformed("unexpected end of section")
        value = self.data[self.pos]
        self.pos += 1
        return value

    def byte_peek(self) -> int:
        if self.pos >= self.end:
            raise Malformed("unexpected end of section")
        return self.data[self.pos]

    def uleb(self) -> int:
        result = shift = 0
        while True:
            b = self.byte()
            result |= (b & 0x7F) << shift
            shift += 7
            if b & 0x80 == 0:
                return result
            if shift > 70:
                raise Malformed("LEB128 too long")

    def sleb(self) -> int:
        result = shift = 0
        while True:
            b = self.byte()
            result |= (b & 0x7F) << shift
            shift += 7
            if b & 0x80 == 0:
                if b & 0x40:
                    result -= 1 << shift
                return result
            if shift > 70:
                raise Malformed("LEB128 too long")

    def skip(self, n: int) -> None:
        if n < 0 or self.pos + n > self.end:
            raise Malformed("immediate runs past the section")
        self.pos += n

    def name(self) -> str:
        n = self.uleb()
        start = self.pos
        self.skip(n)
        return self.data[start : start + n].decode("utf-8", "replace")

    def vec_count(self) -> int:
        return self.uleb()

    def const_expr(self) -> None:
        """Skip one constant expression: a constant or `global.get`, `ref.null` or `ref.func`, then end."""
        op = self.byte()
        if op in (0x41, 0x42, 0xD0):
            self.sleb()
        elif op == 0x43:
            self.skip(4)
        elif op == 0x44:
            self.skip(8)
        elif op in (0x23, 0xD2):
            self.uleb()
        else:
            raise Malformed(f"unexpected opcode 0x{op:02x} in a constant expression")
        if self.byte() != 0x0B:
            raise Malformed("constant expression not terminated by end")


def read_limits(r: Reader) -> tuple[int, int | None, int]:
    flags = r.byte()
    minimum = r.uleb()
    maximum = r.uleb() if flags & 1 else None
    return flags, maximum, minimum


@dataclass
class Module:
    size: int = 0
    sha256: str = ""
    types: list[tuple[list[int], list[int]]] = field(default_factory=list)
    import_list: list[tuple[str, str, int, object]] = field(default_factory=list)
    func_imports: list[int] = field(default_factory=list)
    func_types: list[int] = field(default_factory=list)
    imports: int = 0
    tables: int = 0
    memories: list[tuple[int, int | None, int]] = field(default_factory=list)
    globals: list[tuple[int, int]] = field(default_factory=list)
    globals_seen: bool = False
    exports: dict[str, tuple[int, int]] = field(default_factory=dict)
    start: bool = False
    bodies: int = 0
    elem_nonzero: int = 0
    data_passive: int = 0
    datacount: bool = False
    bulk_ops: int = 0
    bulk_first: int = 0
    simd_or_atomics: int = 0
    unknown_opcodes: int = 0
    custom: list[str] = field(default_factory=list)
    unhandled: list[int] = field(default_factory=list)
    structure: list[str] = field(default_factory=list)


def unhandled_ids(m: Module, role: str) -> list[int]:
    """Section ids the role refuses as unhandled. The verifier refuses a global section; identify
    uses one (the shadow stack)."""
    ids = list(m.unhandled)
    if role == "verifier" and m.globals_seen:
        ids.append(6)
    return sorted(ids)


def walk_body(r: Reader, m: Module) -> None:
    """Walk one function body's instructions up to its final `end` (linear; no nesting needed)."""
    for _ in range(r.vec_count()):  # locals
        r.uleb()
        r.byte()
    while True:
        op = r.byte()
        if op in (0x00, 0x01, 0x05, 0x0F, 0x1A, 0x1B, 0x45, 0xD1):
            pass
        elif op in (0x02, 0x03, 0x04):
            if r.byte_peek() in BLOCKTYPE_BYTES:
                r.byte()
            else:
                r.sleb()
        elif op == 0x0B:
            if r.pos == r.end:
                return
        elif op in (0x0C, 0x0D, 0x10, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0xD2):
            r.uleb()
        elif op == 0x0E:
            for _ in range(r.vec_count() + 1):
                r.uleb()
        elif op == 0x11:
            r.uleb()
            r.uleb()
        elif op == 0x1C:
            for _ in range(r.vec_count()):
                r.byte()
        elif 0x28 <= op <= 0x3E:
            r.uleb()
            r.uleb()
        elif op in (0x3F, 0x40):
            r.byte()
        elif op in (0x41, 0x42):
            r.sleb()
        elif op == 0x43:
            r.skip(4)
        elif op == 0x44:
            r.skip(8)
        elif 0x46 <= op <= 0xC4:
            pass
        elif op == 0xD0:
            r.sleb()
        elif op == 0xFC:
            sub = r.uleb()
            if sub <= 7:
                pass
            elif sub in BULK_FC:
                m.bulk_ops += 1
                m.bulk_first = m.bulk_first or sub
                for _ in range(BULK_FC[sub]):
                    r.uleb()
            elif sub in (15, 16):
                r.uleb()
            else:
                m.unknown_opcodes += 1
                return
        elif op in (0xFD, 0xFE):
            m.simd_or_atomics += 1
            return
        else:
            m.unknown_opcodes += 1
            return


def _section_body(section_id: int, body: Reader, m: Module) -> bool:
    """Decode one parsed section; returns False when the section was consumed without a full parse."""
    if section_id == 1:
        for _ in range(body.vec_count()):
            if body.byte() != 0x60:
                raise Malformed("non-function type")
            params = [body.byte() for _ in range(body.vec_count())]
            results = [body.byte() for _ in range(body.vec_count())]
            m.types.append((params, results))
    elif section_id == 2:
        m.imports = body.vec_count()
        for _ in range(m.imports):
            module, name = body.name(), body.name()
            kind = body.byte()
            if kind == 0:
                typeidx = body.uleb()
                m.func_imports.append(typeidx)
                m.import_list.append((module, name, kind, typeidx))
            elif kind == 1:
                body.byte()  # reference type
                read_limits(body)
                m.import_list.append((module, name, kind, None))
            elif kind == 2:
                read_limits(body)
                m.import_list.append((module, name, kind, None))
            elif kind == 3:
                valtype, mutability = body.byte(), body.byte()
                m.import_list.append((module, name, kind, (valtype, mutability)))
            else:
                raise Malformed(f"import kind {kind}")
    elif section_id == 3:
        m.func_types = [body.uleb() for _ in range(body.vec_count())]
    elif section_id == 4:
        m.tables = body.vec_count()
        for _ in range(m.tables):
            body.byte()  # reference type
            read_limits(body)
    elif section_id == 5:
        for _ in range(body.vec_count()):
            m.memories.append(read_limits(body))
    elif section_id == 6:
        m.globals_seen = True
        for _ in range(body.vec_count()):
            valtype, mutability = body.byte(), body.byte()
            if mutability > 1:
                raise Malformed("global mutability")
            body.const_expr()
            m.globals.append((valtype, mutability))
    elif section_id == 7:
        for _ in range(body.vec_count()):
            name = body.name()
            kind = body.byte()
            index = body.uleb()
            if name in m.exports:
                m.structure.append(f"duplicate export {name}")
            m.exports[name] = (kind, index)
    elif section_id == 8:
        m.start = True
        body.uleb()
    elif section_id == 9:
        for _ in range(body.vec_count()):
            flags = body.uleb()
            if flags != 0:
                m.elem_nonzero += 1
                body.pos = (
                    body.end
                )  # passive or declarative: refused, the rest is not read
                return False
            body.const_expr()
            for _ in range(body.vec_count()):
                body.uleb()
    elif section_id == 10:
        m.bodies = body.vec_count()
        for _ in range(m.bodies):
            size = body.uleb()
            walk_body(Reader(body.data, body.pos, body.pos + size), m)
            body.skip(size)
    elif section_id == 11:
        for _ in range(body.vec_count()):
            flags = body.uleb()
            if flags == 1:
                m.data_passive += 1
                body.pos = body.end  # passive: refused, the rest is not read
                return False
            if flags == 2:
                body.uleb()
            elif flags != 0:
                raise Malformed(f"data segment flags {flags}")
            body.const_expr()
            body.skip(body.uleb())
    elif section_id == 12:
        m.datacount = True
        body.uleb()
    return True


def parse(data: bytes) -> Module:
    """Decode the module's sections. Structural faults (order, duplicates, trailing bytes) are
    recorded in `structure`, so that a violation names them; undecodable bytes raise `Malformed`."""
    if data[:8] != MAGIC:
        raise Malformed("not a wasm 1.0 module")
    m = Module(size=len(data), sha256=hashlib.sha256(data).hexdigest())
    seen: set[int] = set()
    last = 0
    pos = 8
    while pos < len(data):
        section_id = data[pos]
        r = Reader(data, pos + 1)
        size = r.uleb()
        if r.pos + size > len(data):
            raise Malformed("section runs past the end of the module")
        body = Reader(data, r.pos, r.pos + size)
        pos = r.pos + size
        if section_id == 0:
            m.custom.append(body.name())
            continue
        if section_id in seen:
            m.structure.append(f"duplicate section id {section_id}")
        elif section_id < last:
            m.structure.append(f"section id {section_id} out of order after {last}")
        seen.add(section_id)
        last = max(last, section_id)
        if section_id not in PARSED_SECTIONS:
            m.unhandled.append(section_id)
            continue
        if _section_body(section_id, body, m) and body.pos != body.end:
            m.structure.append(f"trailing bytes in section id {section_id}")
    return m


def _type(m: Module, index: int) -> tuple[list[int], list[int]] | None:
    return m.types[index] if 0 <= index < len(m.types) else None


def func_type(m: Module, index: int) -> tuple[list[int], list[int]] | None:
    """The signature of function `index` in the function index space (imports first)."""
    n = len(m.func_imports)
    if index < n:
        return _type(m, m.func_imports[index])
    if index - n >= len(m.func_types):
        return None
    return _type(m, m.func_types[index - n])


def _export_violations(
    m: Module,
    expected: dict[str, tuple[int, tuple[list[int], list[int]] | None]],
    exact: bool = True,
) -> list[str]:
    out: list[str] = []
    if exact and set(m.exports) != set(expected):
        out.append(f"exports {sorted(m.exports)} != {sorted(expected)}")
    for name, (kind, signature) in expected.items():
        if name not in m.exports:
            continue
        got_kind, index = m.exports[name]
        if got_kind != kind:
            out.append(f"export {name} has kind {got_kind}, expected {kind}")
        elif signature is not None and func_type(m, index) != signature:
            out.append(f"export {name} does not have its signature")
    return out


def _memory_violations(m: Module, role: str) -> list[str]:
    if len(m.memories) != 1:
        return [f"{len(m.memories)} memories, expected 1"]
    out: list[str] = []
    flags, maximum, minimum = m.memories[0]
    if flags & 2:
        out.append("memory is shared")
    if flags & 4:
        out.append("memory is 64-bit")
    if role == "verifier":
        if maximum is None or maximum != minimum:
            out.append("memory min and max must be equal (a fixed memory)")
        if minimum * PAGE > MAX_MEMORY_BYTES:
            out.append(f"memory of {minimum * PAGE} bytes exceeds 1 MiB")
    elif role == "identify":
        if maximum is None:
            out.append("memory has no maximum")
        elif minimum > maximum:
            out.append("memory min exceeds max")
        if maximum is not None and maximum * PAGE > MAX_MEMORY_BYTES:
            out.append(f"memory maximum of {maximum * PAGE} bytes exceeds 1 MiB")
    return out


def _identify_import_violations(m: Module) -> list[str]:
    if m.imports != 1:
        return [f"module imports {m.imports} item(s), expected exactly 1"]
    module, name, kind, desc = m.import_list[0]
    out: list[str] = []
    if module != "opencdr":
        out.append(f"import module is {module!r}, expected 'opencdr'")
    if name != "read":
        out.append(f"import name is {name!r}, expected 'read'")
    if kind != 0:
        out.append("import read is not a function")
    elif _type(m, desc) != READ_SIGNATURE:
        out.append("import read does not have the signature (i64, i64, i64) -> i64")
    return out


def _c_decoder_import_violations(m: Module) -> list[str]:
    """The decoder ABI's imports (ADR-0001 decision 2): each of `opencdr.read` and `opencdr.write` once, with its
    signature, and nothing else."""
    out: list[str] = []
    counts: dict[tuple[str, str], int] = {}
    for module, name, kind, desc in m.import_list:
        key = (module, name)
        if key not in C_DECODER_IMPORTS:
            out.append(f"import {module}.{name} is outside the decoder ABI")
        elif kind != 0 or _type(m, desc) != C_DECODER_IMPORTS[key]:
            out.append(f"import {module}.{name} does not have its signature")
        counts[key] = counts.get(key, 0) + 1
    for key in C_DECODER_IMPORTS:
        if counts.get(key, 0) != 1:
            out.append(f"import {key[0]}.{key[1]} must appear exactly once")
    return out


def policy_violations(m: Module, role: str = "verifier") -> list[str]:
    """The load-check rules of `role` (ADR-0001 decision 10) and the constraints the roles share."""
    v: list[str] = []
    bulk_allowed = role in ("c-decoder", "encoder")
    if role == "identify":
        v.extend(_identify_import_violations(m))
    elif role in ("c-decoder", "encoder"):
        v.extend(_c_decoder_import_violations(m))
    elif m.imports:
        v.append(f"module imports {m.imports} item(s)")
    if m.start:
        v.append("start function present")
    unhandled = unhandled_ids(m, role)
    if unhandled:
        v.append(f"unhandled section id {', '.join(str(i) for i in unhandled)}")
    v.extend(m.structure)
    if m.datacount and not bulk_allowed:
        v.append("datacount section present (bulk-memory marker)")
    expected = EXPORTS_BY_ROLE[role]
    v.extend(
        _export_violations(m, expected, exact=role not in ("c-decoder", "encoder"))
    )
    v.extend(_memory_violations(m, role))
    if m.tables > MAX_TABLES:
        v.append(f"{m.tables} tables, at most {MAX_TABLES} (ADR-0001 decision 10)")
    if role == "identify":
        mutable_i32 = sum(
            1 for valtype, mutability in m.globals if valtype == I32 and mutability
        )
        if mutable_i32 > MAX_MUTABLE_I32_GLOBALS:
            v.append(
                f"{mutable_i32} mutable i32 globals, at most {MAX_MUTABLE_I32_GLOBALS}"
            )
    if m.bodies != len(m.func_types):
        v.append("function and code section counts differ")
    if m.elem_nonzero and not bulk_allowed:
        v.append("element segment with flags other than 0 (passive or declarative)")
    if m.data_passive and not bulk_allowed:
        v.append("passive data segment (bulk-memory marker)")
    if m.bulk_ops and not bulk_allowed:
        v.append(f"{m.bulk_ops} bulk instruction(s) (first sub-opcode {m.bulk_first})")
    if m.simd_or_atomics:
        v.append("SIMD or atomic instruction")
    if m.unknown_opcodes:
        v.append("unknown opcode")
    return v


def key_values(m: Module, role: str, violations: list[str]) -> list[str]:
    names = ",".join(f"{mod}.{name}" for mod, name, _kind, _desc in m.import_list)
    lines = [
        f"role={role}",
        f"bytes={m.size}",
        f"sha256={m.sha256}",
        f"functions={len(m.func_types)}",
        f"imports={m.imports}",
        f"import_names={names or 'none'}",
        f"tables={m.tables}",
        f"exports={','.join(sorted(m.exports)) or 'none'}",
        f"custom_sections={','.join(m.custom) or 'none'}",
        f"unhandled_sections={','.join(str(i) for i in unhandled_ids(m, role)) or 'none'}",
        f"start={'present' if m.start else 'none'}",
        f"bulk_ops={m.bulk_ops}",
        f"simd_or_atomics={m.simd_or_atomics}",
        f"unknown_opcodes={m.unknown_opcodes}",
    ]
    if len(m.memories) == 1:
        _flags, maximum, minimum = m.memories[0]
        lines.append(f"memory_min_bytes={minimum * PAGE}")
        lines.append(f"memory_max_bytes={(maximum or 0) * PAGE}")
    lines.append(f"verdict={'ok' if not violations else 'violation'}")
    lines.extend(f"violation: {v}" for v in violations)
    return lines


# --- self-test: modules built in memory; hostile ones must be refused, the real shapes accepted ---


def _leb(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def _sleb(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if (n == 0 and not b & 0x40) or (n == -1 and b & 0x40):
            out.append(b)
            return bytes(out)
        out.append(b | 0x80)


def _vec(items: list[bytes]) -> bytes:
    return _leb(len(items)) + b"".join(items)


def _name(s: str) -> bytes:
    raw = s.encode()
    return _leb(len(raw)) + raw


def _body(code: bytes) -> bytes:
    inner = b"\x00" + code  # no locals
    return _leb(len(inner)) + inner


def _assemble(sections: list[tuple[int, bytes]]) -> bytes:
    out = bytearray(MAGIC)
    for section_id, payload in sections:
        out += bytes([section_id]) + _leb(len(payload)) + payload
    return bytes(out)


NOP_RETURN = b"\x41\x00\x0b"  # i32.const 0; end
FUNCTION_TYPES = _vec(
    [
        b"\x60" + _vec([]) + _vec([bytes([I32])]),
        b"\x60" + _vec([bytes([I64])]) + _vec([bytes([I32])]),
    ]
)
EXPORTS = _vec(
    [
        _name("memory") + b"\x02" + _leb(0),
        _name("opencdr_window") + b"\x00" + _leb(0),
        _name("opencdr_verify_step") + b"\x00" + _leb(1),
        _name("opencdr_verify_end") + b"\x00" + _leb(2),
    ]
)


def _verifier_sections(
    *, window_code: bytes = NOP_RETURN, memory: bytes | None = None
) -> list[tuple[int, bytes]]:
    memory = memory if memory is not None else _vec([b"\x01" + _leb(16) + _leb(16)])
    return [
        (1, FUNCTION_TYPES),
        (3, _vec([_leb(0), _leb(1), _leb(0)])),
        (5, memory),
        (7, EXPORTS),
        (10, _vec([_body(window_code), _body(NOP_RETURN), _body(NOP_RETURN)])),
    ]


def verifier_hostile_cases() -> dict[str, bytes]:
    base = _verifier_sections()

    def with_section(section_id: int, payload: bytes) -> list[tuple[int, bytes]]:
        return sorted([*base, (section_id, payload)], key=lambda s: s[0])

    return {
        "import": _assemble(
            with_section(2, _vec([_name("env") + _name("g") + b"\x00" + _leb(0)]))
        ),
        "memory.copy": _assemble(
            _verifier_sections(
                window_code=b"\x41\x00\x41\x00\x41\x00\xfc\x0a\x00\x00\x0b"
            )
        ),
        "start function": _assemble(with_section(8, _leb(0))),
        "two memories": _assemble(
            _verifier_sections(memory=_vec([b"\x01" + _leb(16) + _leb(16)] * 2))
        ),
        "shared memory": _assemble(
            _verifier_sections(memory=_vec([b"\x03" + _leb(16) + _leb(16)]))
        ),
        "two tables": _assemble(
            with_section(4, _vec([b"\x70\x00\x00", b"\x70\x00\x00"]))
        ),
        "duplicated section": _assemble(with_section(7, EXPORTS)),
        "out of order": _assemble([base[1], base[0], *base[2:]]),
        "trailing bytes": _assemble([*base[:3], (7, EXPORTS + b"\x00"), *base[4:]]),
        "unhandled tag section": _assemble(with_section(13, _vec([]))),
        "global section": _assemble(
            with_section(6, _vec([bytes([I32, 0x01]) + b"\x41\x00\x0b"]))
        ),
        "unknown opcode": _assemble(_verifier_sections(window_code=b"\xff\x0b")),
    }


IDENTIFY_TYPES = _vec(
    [
        b"\x60" + _vec([bytes([I64])] * 3) + _vec([bytes([I64])]),  # read
        b"\x60" + _vec([bytes([I64])]) + _vec([bytes([I32])]),  # identify
    ]
)
READ_IMPORT = _name("opencdr") + _name("read") + b"\x00" + _leb(0)
IDENTIFY_EXPORT_SECTION = _vec(
    [_name("memory") + b"\x02" + _leb(0), _name("opencdr_identify") + b"\x00" + _leb(1)]
)
IDENTIFY_MEMORY = _vec([b"\x01" + _leb(1) + _leb(16)])
GLOBAL_MUTABLE_I32 = (
    bytes([I32, 0x01]) + b"\x41" + _sleb(65536) + b"\x0b"
)  # shadow stack at 64 KiB
IDENTIFY_DATA = _vec(
    [b"\x00" + b"\x41" + _sleb(1024) + b"\x0b" + _leb(2) + b"hi"]
)  # active segment


def _identify_sections(
    *,
    imports: list[bytes] | None = None,
    exports: bytes = IDENTIFY_EXPORT_SECTION,
    memory: bytes = IDENTIFY_MEMORY,
    globals_: bytes | None = None,
    body: bytes = NOP_RETURN,
    start: bool = False,
    types: bytes = IDENTIFY_TYPES,
) -> list[tuple[int, bytes]]:
    imports = imports if imports is not None else [READ_IMPORT]
    globals_ = globals_ if globals_ is not None else _vec([GLOBAL_MUTABLE_I32])
    sections = [
        (1, types),
        (2, _vec(imports)),
        (3, _vec([_leb(1)])),
        (5, memory),
        (6, globals_),
        (7, exports),
        (10, _vec([_body(body)])),
        (11, IDENTIFY_DATA),
    ]
    if start:
        sections.append((8, _leb(1)))
    return sorted(sections, key=lambda s: s[0])


def identify_hostile_cases() -> dict[str, bytes]:
    extra_export = _vec(
        [
            _name("memory") + b"\x02" + _leb(0),
            _name("opencdr_identify") + b"\x00" + _leb(1),
            _name("extra") + b"\x00" + _leb(1),
        ]
    )
    return {
        "extra import": _assemble(
            _identify_sections(
                imports=[
                    READ_IMPORT,
                    _name("opencdr") + _name("write") + b"\x00" + _leb(0),
                ]
            )
        ),
        "wrong import module": _assemble(
            _identify_sections(
                imports=[_name("env") + _name("read") + b"\x00" + _leb(0)]
            )
        ),
        "wrong import name": _assemble(
            _identify_sections(
                imports=[_name("opencdr") + _name("write") + b"\x00" + _leb(0)]
            )
        ),
        "wrong import signature": _assemble(
            _identify_sections(
                imports=[_name("opencdr") + _name("read") + b"\x00" + _leb(1)]
            )
        ),
        "extra export": _assemble(_identify_sections(exports=extra_export)),
        "memory.fill": _assemble(
            _identify_sections(body=b"\x41\x00\x41\x00\x41\x00\xfc\x0b\x00\x0b")
        ),
        "start function": _assemble(_identify_sections(start=True)),
        "shared memory": _assemble(
            _identify_sections(memory=_vec([b"\x03" + _leb(1) + _leb(16)]))
        ),
        "third global": _assemble(
            _identify_sections(globals_=_vec([GLOBAL_MUTABLE_I32] * 3))
        ),
    }


def c_decoder_self_test() -> int:
    """Each c-decoder fixture (scripts/wasm_check_cdecoder.py) is accepted, or refused with the text of the rule it
    names. A refusal for another reason fails, so no fixture passes by breaking an unrelated rule."""
    # The fixtures are a sibling module; they import this one's encoder helpers, so the import waits for the call.
    from wasm_check_cdecoder import cases as c_decoder_cases

    failures = 0
    for name, data, expected in c_decoder_cases():
        try:
            violations = policy_violations(parse(data), "c-decoder")
        except (Malformed, IndexError) as err:
            violations = [f"malformed: {err}"]
        if expected is None:
            good, want = not violations, "no violation"
        else:
            good = any(expected in line for line in violations)
            want = f"a violation naming {expected!r}"
        if good:
            verb = "accepted" if expected is None else "refused"
            print(f"self-test: ok c-decoder {verb}: {name}")
        else:
            print(f"self-test: FAIL c-decoder {name}: want {want}, got {violations}")
            failures += 1
    return 1 if failures else 0


def self_test() -> int:
    failures = 0
    cases: list[tuple[str, str, bytes, bool]] = [
        ("verifier", "real shape", _assemble(_verifier_sections()), True),
        ("identify", "minimal identify shape", _assemble(_identify_sections()), True),
    ]
    cases += [
        ("verifier", name, data, False)
        for name, data in verifier_hostile_cases().items()
    ]
    cases += [
        ("identify", name, data, False)
        for name, data in identify_hostile_cases().items()
    ]
    with tempfile.TemporaryDirectory() as tmp:
        for role, name, data, accepted in cases:
            path = pathlib.Path(tmp) / f"{role}-{name.replace(' ', '_')}.wasm"
            path.write_bytes(data)
            code = main(["wasm_check.py", "--role", role, str(path)])
            want = 0 if accepted else 1
            if code != want:
                print(f"self-test: FAIL {role} {name}: exit {code}, want {want}")
                failures += 1
            else:
                verb = "accepted" if accepted else "refused"
                print(f"self-test: ok {role} {verb}: {name}")
    failures += c_decoder_self_test()
    return 1 if failures else 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        prog="wasm_check.py",
        description="Shape check of a wasm module (see the module docstring).",
    )
    parser.add_argument("module", nargs="?", help="the module to check")
    parser.add_argument(
        "--role",
        choices=ROLES,
        default="verifier",
        help="the rules to apply (default: verifier)",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="check the hostile and the accepted shapes",
    )
    args = parser.parse_args(argv[1:])
    if args.self_test:
        return self_test()
    if args.module is None:
        parser.error("a module is required, or --self-test")
    try:
        data = pathlib.Path(args.module).read_bytes()
    except OSError as err:
        print(f"unreadable: {err}")
        return 2
    try:
        module = parse(data)
    except (Malformed, IndexError) as err:
        print(f"malformed: {err}")
        return 2
    violations = policy_violations(module, args.role)
    for line in key_values(module, args.role, violations):
        print(line)
    return 0 if not violations else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
