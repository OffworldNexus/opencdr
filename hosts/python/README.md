# opencdr (Python)

Disarm a file into a fresh one that fits a policy. The input is decoded in a sandboxed WebAssembly module, the intermediate
representation it emits is checked by a verifier, and a new file is encoded from that verified representation alone.
OpenCDR does not detect malicious documents; the output depends only on the verified representation and the policy.

```python
from opencdr import Engine, Policy

engine = Engine()  # keep one per process: the first disarm compiles the modules
result = engine.disarm(
    data, Policy(kind="image", max_dimensions=(2048, 2048), output_format="png")
)
if result.status == "disarmed":
    open("clean.png", "wb").write(result.bytes)
else:
    print(result.code, result.key, result.message)
```

- Keys are the CLI's keys in snake_case (`max_dimensions`). camelCase is a usage error with a hint.
- A wrong policy raises `UsageError` when it is built. A refused document is a `Rejected` object (`status == "rejected"`).
- `Engine.disarm` releases the GIL and may be called from many threads. An engine created before `fork` refuses to run in
  the child: create a new one there.
- `disarm(data, policy)` builds an engine for each call, so it compiles the modules every time.
- A Python package for one platform is not published yet (release gate, #35). Build from a checkout with
  `make modules` and `uv sync --project hosts/python`.
