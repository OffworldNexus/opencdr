// The Node surface of `make e2e-hosts`: one engine, every case of the manifest. Each manifest line is `name|input|tokens`
// (tokens: `key=value`, with `--or` between alternatives, in the snake_case keys of the CLI). The keys are spelled in Node's
// camelCase before they reach the native host, as a Node user would write them. The output bytes of a disarmed case go to
// `<outdir>/<name>.bin`, and each case prints `=== <name>` and the conformance summary.
//
// Run as `node scripts/e2e/node_surface.mjs <manifest> <outdir>`.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { NativeEngine } from "../../hosts/node/native.js";

const camel = (key) => key.replace(/_([a-z])/g, (_, letter) => letter.toUpperCase());

function settingsOf(tokens) {
  const lists = [[]];
  for (const token of tokens) {
    if (token === "--or") {
      lists.push([]);
      continue;
    }
    const at = token.indexOf("=");
    lists[lists.length - 1].push([camel(token.slice(0, at)), token.slice(at + 1)]);
  }
  return lists.map((pairs) => Object.fromEntries(pairs));
}

const [manifest, outdir] = process.argv.slice(2);
if (!manifest || !outdir) {
  process.stderr.write("usage: node_surface.mjs <manifest> <outdir>\n");
  process.exit(2);
}
const engine = new NativeEngine();
for (const line of readFileSync(manifest, "utf8").split("\n")) {
  if (line.trim() === "") continue;
  const [name, inputPath, tokens] = line.split("|");
  const record = engine.summarize(readFileSync(inputPath), JSON.stringify(settingsOf(tokens.split(/\s+/))));
  if (record.bytes.length > 0) writeFileSync(join(outdir, `${name}.bin`), record.bytes);
  process.stdout.write(`=== ${name}\n${record.summary}\n`);
}
