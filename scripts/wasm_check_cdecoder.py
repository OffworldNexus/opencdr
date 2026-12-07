"""The c-decoder role's self-test fixtures (scripts/wasm_check.py --self-test; docs/design/c-guest-build.md).

Each case is a module built in memory with its expected outcome: `None` for an accepted shape, otherwise a substring
the checker must print for that module. The self-test fails when the substring is missing, so every refusal is shown
to come from the rule it names. The decode export's function index is computed from the fixture's own function
imports, so adding or dropping an import moves the export without breaking the other fixtures.

Imports the encoder helpers and the types from wasm_check.py; the rules themselves stay there.
"""

from __future__ import annotations

from wasm_check import I32, I64, _assemble, _body, _leb, _name, _vec

# Function types of the decoder ABI (ADR-0001 decision 2) and the entry point (decision 3), by type index.
READ_TYPE, WRITE_TYPE, DECODE_TYPE = 0, 1, 2
TYPES = _vec(
    [
        b"\x60" + _vec([bytes([I64])] * 3) + _vec([bytes([I64])]),
        b"\x60" + _vec([bytes([I64])] * 2) + _vec([bytes([I64])]),
        b"\x60"
        + _vec([bytes([t]) for t in (I64, I32, I32, I64, I64, I32)])
        + _vec([bytes([I32])]),
    ]
)
# One import entry: its encoded bytes and whether it is a function (only functions take an index in the decode export).
Import = tuple[bytes, bool]
ONE_PAGE = b"\x01" + _leb(1) + _leb(4)  # a memory: min 1 page, max 4
# i32.const 0 x3, memory.fill (bulk memory, which this role allows), then the i32 result.
DECODE_BODY = b"\x41\x00\x41\x00\x41\x00\xfc\x0b\x00\x41\x00\x0b"


def func_import(module: str, name: str, typeidx: int) -> Import:
    return (_name(module) + _name(name) + b"\x00" + _leb(typeidx), True)


READ = func_import("opencdr", "read", READ_TYPE)
WRITE = func_import("opencdr", "write", WRITE_TYPE)


def sections(
    *,
    imports: list[Import] | None = None,
    memory: list[bytes] | None = None,
    start: bool = False,
) -> list[tuple[int, bytes]]:
    """A decoder-shaped module: the given imports (default read and write), the memory entries (default one) and
    the decode export at the index after the function imports."""
    imports = [READ, WRITE] if imports is None else imports
    memory = [ONE_PAGE] if memory is None else memory
    function_imports = sum(1 for _raw, is_function in imports if is_function)
    exports = _vec(
        [
            _name("memory") + b"\x02" + _leb(0),
            _name("opencdr_decode") + b"\x00" + _leb(function_imports),
        ]
    )
    out = [
        (1, TYPES),
        (2, _vec([raw for raw, _is_function in imports])),
        (3, _vec([_leb(DECODE_TYPE)])),
        (5, _vec(memory)),
        (7, exports),
        (10, _vec([_body(DECODE_BODY)])),
    ]
    if start:
        out.append(
            (8, _leb(function_imports))
        )  # the start index: a function of the module
    return sorted(out, key=lambda section: section[0])


def _module(
    *,
    imports: list[Import] | None = None,
    memory: list[bytes] | None = None,
    start: bool = False,
) -> bytes:
    return _assemble(sections(imports=imports, memory=memory, start=start))


def cases() -> list[tuple[str, bytes, str | None]]:
    """(name, module bytes, the substring the checker must print, or None for an accepted module)."""
    wasi_write = func_import("wasi_snapshot_preview1", "fd_write", WRITE_TYPE)
    env_memory: Import = (
        _name("env") + _name("memory") + b"\x02\x00" + _leb(1),
        False,
    )
    env_table: Import = (
        _name("env") + _name("table") + b"\x01\x70\x00" + _leb(1),
        False,
    )
    env_global: Import = (
        _name("env") + _name("g") + b"\x03" + bytes([I32, 0x00]),
        False,
    )
    read_as_memory: Import = (
        _name("opencdr") + _name("read") + b"\x02\x00" + _leb(1),
        False,
    )
    write_typed_as_read = func_import("opencdr", "write", READ_TYPE)
    return [
        ("decoder shape with bulk memory", _module(), None),
        (
            "extra import",
            _module(imports=[READ, WRITE, wasi_write]),
            "import wasi_snapshot_preview1.fd_write is outside the decoder ABI",
        ),
        (
            "no read import",
            _module(imports=[WRITE]),
            "import opencdr.read must appear exactly once",
        ),
        (
            "two memories",
            _module(memory=[ONE_PAGE, ONE_PAGE]),
            "2 memories, expected 1",
        ),
        ("start function", _module(start=True), "start function present"),
        (
            "imported memory",
            _module(imports=[READ, WRITE, env_memory], memory=[]),
            "import env.memory is outside the decoder ABI",
        ),
        (
            "imported table",
            _module(imports=[READ, WRITE, env_table]),
            "import env.table is outside the decoder ABI",
        ),
        (
            "imported global",
            _module(imports=[READ, WRITE, env_global]),
            "import env.g is outside the decoder ABI",
        ),
        (
            "duplicate read",
            _module(imports=[READ, READ, WRITE]),
            "import opencdr.read must appear exactly once",
        ),
        (
            "read imported as a memory",
            _module(imports=[read_as_memory, WRITE]),
            "import opencdr.read does not have its signature",
        ),
        (
            "write with the wrong signature",
            _module(imports=[READ, write_typed_as_read]),
            "import opencdr.write does not have its signature",
        ),
    ]
