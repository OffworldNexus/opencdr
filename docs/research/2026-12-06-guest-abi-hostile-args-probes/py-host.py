# /// script
# requires-python = ">=3.12"
# dependencies = ["wasmtime==51.0.0"]
# ///
# Same contract as rs-host/src/main.rs (variants naive, naive-sum, checked32, checked64, cached).
import sys
from wasmtime import (
    Config,
    Engine,
    Store,
    Module,
    Linker,
    Memory,
    SharedMemory,
    MemoryType,
    Limits,
    FuncType,
    ValType,
    Func,
)

M64 = (1 << 64) - 1


def main():
    wasm, variant, action, threads, m64_on, refuse = sys.argv[1:7]
    rest = sys.argv[7:]
    args = [int(x) for x in rest if x.lstrip("-").isdigit()]
    cfg = Config()
    cfg.wasm_threads = threads != "off"
    cfg.shared_memory = threads == "shared"
    cfg.wasm_memory64 = m64_on == "on"
    engine = Engine(cfg)
    try:
        module = Module.from_file(engine, wasm)
    except Exception as e:
        print("RESULT compile-refused:", str(e).splitlines()[0])
        return
    store = Store(engine)
    linker = Linker(engine)
    st = {
        "input": bytes([0x5A]) * 10000,
        "pos": 0,
        "out": bytearray(),
        "mem": None,
        "cached": 0,
    }
    m64 = False
    shared = None
    for imp in module.imports:
        ty = imp.type
        if isinstance(ty, MemoryType):
            m64 = ty.is_64
            if refuse == "on" and (ty.is_64 or ty.is_shared):
                print(
                    f"RESULT refused-at-instantiation: env.memory is_64={ty.is_64} is_shared={ty.is_shared}"
                )
                return
            if ty.is_shared:
                shared = SharedMemory(engine, ty)
                linker.define(store, "env", "memory", shared)
            else:
                mem = Memory(store, ty)
                st["mem"] = mem
                st["cached"] = mem.data_len(store)
                linker.define(store, "env", "memory", mem)

    def size(ctx):
        return st["cached"] if variant == "cached" else st["mem"].data_len(ctx)

    def do_write(ctx, rp, rn):
        mem = st["mem"]
        if variant == "naive":
            data = mem.read(ctx, rp, rp + rn)  # F10 naive: Python slice rules
            st["out"] += data
            return len(data)
        if variant == "naive-sum":
            p, n = rp & M64, rn & M64
            if (p + n) & M64 > mem.data_len(ctx):
                return -1
            data = mem.read(ctx, p, (p + n) & M64)
            st["out"] += data
            return len(data)
        if variant in ("checked32", "cached"):
            p, n = rp & 0xFFFFFFFF, rn & 0xFFFFFFFF
        else:  # checked64: no truncation, unbounded ints cannot wrap
            p, n = rp & M64, rn & M64
        if p + n > size(ctx):
            return -1
        if n == 0:
            return 0
        data = mem.read(ctx, p, p + n)
        st["out"] += data
        return len(data)

    def do_read(ctx, rp, rn):
        mem = st["mem"]
        remaining = len(st["input"]) - st["pos"]
        if variant == "naive":
            chunk = min(max(rn, 0), remaining)
            p = rp
        elif variant == "naive-sum":
            chunk = min(max(rn, 0), remaining)
            p = rp & M64
            if (p + chunk) & M64 > mem.data_len(ctx):
                return -1
        elif variant in ("checked32", "cached"):
            chunk = min(rn & 0xFFFFFFFF, remaining)
            p = rp & 0xFFFFFFFF
            if p + chunk > size(ctx):
                return -1
        else:
            chunk = min(rn & M64, remaining)
            p = rp & M64
            if p + chunk > size(ctx):
                return -1
        piece = st["input"][st["pos"] : st["pos"] + chunk]
        if chunk > 0 or variant == "naive":
            mem.write(ctx, piece, p)  # naive: slice rules may raise IndexError
        st["pos"] += chunk
        return chunk

    i64 = [ValType.i64(), ValType.i64()] if m64 else [ValType.i32(), ValType.i32()]
    fty = FuncType(i64, [ValType.i32()])
    linker.define_func(
        "opencdr", "write", fty, lambda c, p, n: do_write(c, p, n), access_caller=True
    )
    linker.define_func(
        "opencdr", "read", fty, lambda c, p, n: do_read(c, p, n), access_caller=True
    )

    def reenter(c, p, n):
        grow = c.get("grow")
        grow(c, 1)
        return do_write(c, p, n)

    linker.define_func(
        "opencdr",
        "reenter",
        FuncType([ValType.i32(), ValType.i32()], [ValType.i32()]),
        reenter,
        access_caller=True,
    )

    if action == "validate":
        Module.validate(engine, open(wasm, "rb").read())
        for imp in module.imports:
            print("IMPORT", imp.module, imp.name, type(imp.type).__name__)
        for exp in module.exports:
            print("EXPORT", exp.name)
        print("RESULT validated")
        return
    inst = linker.instantiate(store, module)
    if action == "instantiate":
        print("RESULT instantiated")
        return
    try:
        if shared is not None or action == "defined-wait":
            name = "wait_1ms" if rest and rest[0] == "1ms" else "wait_forever"
            r = inst.exports(store)[name](store)
            print(f"RESULT ret={r} ({name})")
            return
        if action == "call-read":
            r = inst.exports(store)["read"](store, *args[:2])
        elif action == "call-write":
            r = inst.exports(store)["write"](store, *args[:2])
        elif action == "call-grow-write":
            r = inst.exports(store)["grow_write"](store, *args[:3])
        elif action == "call-reenter":
            r = inst.exports(store)["reenter"](store, *args[:2])
        out = bytes(st["out"])
        print(
            f"RESULT ret={r} out_len={len(out)} out_hex={out[:8].hex()} pages={st['mem'].size(store)}"
        )
    except Exception as e:
        out = bytes(st["out"])
        print(
            f"RESULT exception {type(e).__name__}: {str(e).splitlines()[0] if str(e) else ''} out_len={len(out)}"
        )


if __name__ == "__main__":
    main()
