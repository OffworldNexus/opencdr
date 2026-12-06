// Research probe (#107). Usage: node run_v8.mjs GUEST.wasm
// Prints a JSON array, one object per matrix case, to stdout. Zero imports are required; every case
// uses a fresh instance (one document per VM).
import fs from 'node:fs';
import crypto from 'node:crypto';

const MODES = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256];
const IMAGES = [0, 1, 2, 3];
const SIZES = [64, 512];
const mod = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
if (WebAssembly.Module.imports(mod).length !== 0) throw new Error('guest has imports');
const rows = [];
for (const size of SIZES) for (const image of IMAGES) for (const mode of MODES) {
  const e = new WebAssembly.Instance(mod, {}).exports;
  const row = { mode, image, size };
  try {
    const len = e.guest_encode(size, size, 75, mode, image);
    const out = Buffer.from(e.memory.buffer, e.guest_out_ptr(), len);
    row.enc = crypto.createHash('sha256').update(out).digest('hex');
    row.dec = (e.guest_decode_self() >>> 0).toString(16).padStart(8, '0');
    row.status = 'ok';
  } catch (err) {
    row.status = `TRAP ${err.message}`;
  }
  rows.push(row);
}
console.log(JSON.stringify(rows));
