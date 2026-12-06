# /// script
# requires-python = ">=3.12"
# dependencies = ["wasmtime==51.0.0"]
# ///
"""Research probe (#107). Compares native, wasmtime 51.0.0 and V8 over the guest matrix.
Usage: uv run --no-project run_wasmtime.py GUEST.wasm NATIVE_BIN OUT.tsv WORKDIR
One fresh instance per case; the guest must have zero imports. Writes full sha256 per engine."""

import csv, hashlib, json, pathlib, subprocess, sys
import wasmtime

MODES = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256]
IMAGES = [0, 1, 2, 3]
SIZES = [64, 512]


def native(exe, work, size, mode, image):
    out = work / f"n-{size}-{mode}-{image}.jpg"
    line = subprocess.run(
        [exe, str(out), str(size), str(size), "75", str(mode), str(image)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return hashlib.sha256(out.read_bytes()).hexdigest(), line.split("dec=")[1].strip()


def wasmtime_case(engine, module, size, mode, image):
    store = wasmtime.Store(engine)
    ex = wasmtime.Instance(store, module, []).exports(store)
    try:
        n = ex["guest_encode"](store, size, size, 75, mode, image)
        ptr = ex["guest_out_ptr"](store)
        data = ex["memory"].read(store, ptr, ptr + n)
        return (
            hashlib.sha256(data).hexdigest(),
            f"{ex['guest_decode_self'](store) & 0xFFFFFFFF:08x}",  # wasmtime returns i32 (signed)
            "ok",
        )
    except Exception as e:  # wasmtime.Trap and friends
        return "", "", f"TRAP {type(e).__name__}: {e}"


def main():
    guest, exe, out_tsv, work = sys.argv[1:5]
    work = pathlib.Path(work)
    work.mkdir(parents=True, exist_ok=True)
    engine = wasmtime.Engine()
    module = wasmtime.Module.from_file(engine, guest)
    if list(module.imports):
        sys.exit(f"guest has imports: {[i.name for i in module.imports]}")
    v8_out = subprocess.run(
        ["node", str(pathlib.Path(__file__).with_name("run_v8.mjs")), guest],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    v8 = {(r["mode"], r["image"], r["size"]): r for r in json.loads(v8_out)}
    header = [
        "mode",
        "image",
        "size",
        "native_enc",
        "wasmtime_enc",
        "v8_enc",
        "native_dec",
        "wasmtime_dec",
        "v8_dec",
        "status",
    ]
    rows, counts = [], {"equal": 0, "DIFF": 0, "TRAP": 0}
    for size in SIZES:
        for image in IMAGES:
            for mode in MODES:
                nenc, ndec = native(exe, work, size, mode, image)
                wenc, wdec, wst = wasmtime_case(engine, module, size, mode, image)
                r = v8[(mode, image, size)]
                if wst != "ok" or r["status"] != "ok":
                    status = "TRAP"
                elif nenc == wenc == r["enc"] and ndec == wdec == r["dec"]:
                    status = "equal"
                else:
                    status = "DIFF"
                counts[status] += 1
                rows.append(
                    [
                        mode,
                        image,
                        size,
                        nenc,
                        wenc,
                        r.get("enc", ""),
                        ndec,
                        wdec,
                        r.get("dec", ""),
                        status
                        if status != "TRAP"
                        else f"TRAP wasmtime={wst} v8={r['status']}",
                    ]
                )
    with open(out_tsv, "w", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(header)
        w.writerows(rows)
    print(f"{len(rows)} cases: {counts}")


if __name__ == "__main__":
    main()
