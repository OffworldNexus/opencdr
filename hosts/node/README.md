# opencdr (Node)

Disarm a file into a fresh one that fits a policy. The input is decoded in a sandboxed WebAssembly module, the intermediate
representation it emits is checked by a verifier, and a new file is encoded from that verified representation alone.
OpenCDR does not detect malicious documents; the output depends only on the verified representation and the policy.

```js
import { readFile, writeFile } from "node:fs/promises";
import { Engine } from "opencdr";

const engine = new Engine(); // keep one per process: the first disarm compiles the modules, on the thread pool
const result = await engine.disarm(await readFile("upload.png"), {
  kind: "image",
  maxDimensions: [2048, 2048],
  outputFormat: "png",
});
if (result.status === "disarmed") await writeFile("clean.png", result.bytes);
else console.log(result.code, result.key, result.message);
```

- Keys are camelCase (`maxDimensions`). snake_case is a usage error with a hint.
- A wrong policy throws `UsageError` before any input is read. A refused document resolves a `Rejected` object.
- `disarm` runs on the libuv thread pool and never blocks the JavaScript thread. `disarmSync` blocks the caller.
- The module-level `disarm(input, policy)` builds an engine per call, so it compiles the modules every time.
- A npm package for one platform is not published yet (release gate, #35). Build from a checkout with
  `make modules` and `make node-addon`.
