// Same contract as rs-host/src/main.rs. Usage:
//   node node-host.mjs <wasm> <variant> <action> <memtype> [args...]
// variant: naive | naive-sum | checked32 | checked64 | cached | cached-naive
// memtype: i32 (4..64) | i32s (1..16) | i32big (65536..65536) | i64 | shared | none (module defines its own memory)
// action : call-read <ptr> <cap> | call-write <ptr> <len> | call-grow-write <pages> <ptr> <len>
//          | call-reenter <ptr> <len> | wait <forever|1ms> | scan
import fs from 'node:fs';
import { check } from './scan_run.mjs';

const [, , wasmPath, variant, action, memtype, ...rest] = process.argv;
const nums = rest.filter((s) => /^-?\d+$/.test(s)).map((s) => BigInt(s));
const M64 = (1n << 64n) - 1n;
const bytes = fs.readFileSync(wasmPath);
const input = new Uint8Array(10000).fill(0x5a);
const st = { pos: 0, out: [], cachedView: null };
let inst = null;
let mem = null;

function line(s) { console.log('RESULT ' + s); }

// ---- section scanner: reports imports and memory declarations before any instantiation
function leb(buf, pos) {
  let result = 0n, shift = 0n, b;
  do { b = buf[pos++]; result |= BigInt(b & 0x7f) << shift; shift += 7n; } while (b & 0x80);
  return [result, pos];
}
function readName(buf, pos) {
  let [len, p] = leb(buf, pos); const n = Number(len);
  return [new TextDecoder().decode(buf.subarray(p, p + n)), p + n];
}
function readLimits(buf, pos) {
  const flags = buf[pos++];
  let [min, p] = leb(buf, pos); let max = null;
  if (flags & 1) { [max, p] = leb(buf, p); }
  return [{ flags, min: min.toString(), max: max === null ? null : max.toString(), shared: !!(flags & 2), is64: !!(flags & 4) }, p];
}
function scan(buf) {
  const out = { imports: [], definedMemories: [] };
  let pos = 8;
  while (pos < buf.length) {
    const id = buf[pos++];
    let [size, p] = leb(buf, pos); pos = p; const end = pos + Number(size);
    if (id === 2) {
      let [count, q] = leb(buf, pos); let c = Number(count);
      for (let i = 0; i < c; i++) {
        let mod, name; [mod, q] = readName(buf, q); [name, q] = readName(buf, q);
        const kind = buf[q++];
        const imp = { module: mod, name, kind: ['func', 'table', 'memory', 'global', 'tag'][kind] };
        if (kind === 0) { [, q] = leb(buf, q); }
        else if (kind === 1) { q++; const [l, r] = readLimits(buf, q); imp.limits = l; q = r; }
        else if (kind === 2) { const [l, r] = readLimits(buf, q); imp.limits = l; q = r; }
        else if (kind === 3) { q += 2; }
        else if (kind === 4) { q++; [, q] = leb(buf, q); }
        out.imports.push(imp);
      }
    } else if (id === 5) {
      let [count, q] = leb(buf, pos); let c = Number(count);
      for (let i = 0; i < c; i++) { const [l, r] = readLimits(buf, q); out.definedMemories.push(l); q = r; }
    }
    pos = end;
  }
  return out;
}

if (action === 'scan') { line(JSON.stringify(scan(bytes))); process.exit(0); }

if (memtype === 'i32') mem = new WebAssembly.Memory({ initial: 4, maximum: 64 });
else if (memtype === 'i32s') mem = new WebAssembly.Memory({ initial: 1, maximum: 16 });
else if (memtype === 'i32big') mem = new WebAssembly.Memory({ initial: 65536, maximum: 65536 });
else if (memtype === 'i64') mem = new WebAssembly.Memory({ initial: 1n, maximum: 16n, address: 'i64' });
else if (memtype === 'shared') mem = new WebAssembly.Memory({ initial: 1, maximum: 16, shared: true });
else if (memtype === 'none') mem = null;
else throw new Error('memtype');
st.cachedView = mem ? new Uint8Array(mem.buffer) : null;

// #197: the section gate runs before any compile or instantiation (scan_run.mjs is probe code).
const gate = check(bytes);
if (!gate.ok) { line('scan-refused: ' + gate.reason); process.exit(0); }

let mod;
try { mod = new WebAssembly.Module(bytes); } catch (e) { line('compile-refused: ' + e.message.split('\n')[0]); process.exit(0); }

const size = () => (variant.startsWith('cached') ? st.cachedView.length : mem.buffer.byteLength);
const view = () => (variant.startsWith('cached') ? st.cachedView : new Uint8Array(mem.buffer));
const u32 = (x) => Number(BigInt.asUintN(32, BigInt(x)));
const u64 = (x) => BigInt.asUintN(64, BigInt(x));

function doWrite(rp, rn) {
  if (variant === 'naive' || variant === 'cached-naive') {
    const v = view();
    const p = Number(BigInt(rp)), n = Number(BigInt(rn));
    const piece = new Uint8Array(v.buffer, p, n);      // V8 throws RangeError when out of range
    if (variant === 'cached-naive') {
      const got = v.slice(p, p + n);
      st.out.push(...got); return got.length;
    }
    st.out.push(...piece); return n;
  }
  if (variant === 'naive-sum') {
    // BigInt arithmetic: no wrap, so the sum check is exact; slicing is native
    const p = u64(rp), n = u64(rn);
    if (p + n > BigInt(mem.buffer.byteLength)) return -1;
    const got = new Uint8Array(mem.buffer, Number(p), Number(n)); st.out.push(...got); return got.length;
  }
  let p, n;
  if (variant === 'checked64') { p = u64(rp); n = u64(rn); }
  else { p = BigInt(u32(rp)); n = BigInt(u32(rn)); }
  if (p + n > BigInt(size())) return -1;
  if (n === 0n) return 0;
  const got = view().slice(Number(p), Number(p + n));
  st.out.push(...got); return got.length;
}

function doRead(rp, rn) {
  const remaining = input.length - st.pos;
  let chunk, p;
  if (variant === 'naive' || variant === 'cached-naive') {
    chunk = Math.min(Math.max(Number(BigInt(rn)), 0), remaining); p = Number(BigInt(rp));
    if (variant === 'cached-naive') { st.cachedView.set(input.subarray(st.pos, st.pos + chunk), p); st.pos += chunk; return chunk; }
    new Uint8Array(mem.buffer, p, chunk).set(input.subarray(st.pos, st.pos + chunk));
    st.pos += chunk; return chunk;
  }
  if (variant === 'naive-sum') {
    chunk = Number(BigInt.asUintN(64, BigInt(rn)) < BigInt(remaining) ? BigInt.asUintN(64, BigInt(rn)) : BigInt(remaining));
    const pp = u64(rp);
    if (pp + BigInt(chunk) > BigInt(mem.buffer.byteLength)) return -1;
    new Uint8Array(mem.buffer, Number(pp), chunk).set(input.subarray(st.pos, st.pos + chunk));
    st.pos += chunk; return chunk;
  }
  if (variant === 'checked64') {
    const n = u64(rn); chunk = Number(n < BigInt(remaining) ? n : BigInt(remaining)); p = u64(rp);
    if (p + BigInt(chunk) > BigInt(size())) return -1;
  } else {
    chunk = Math.min(u32(rn), remaining); p = BigInt(u32(rp));
    if (p + BigInt(chunk) > BigInt(size())) return -1;
    p = Number(p);
  }
  if (chunk > 0) view().set(input.subarray(st.pos, st.pos + chunk), Number(p));
  st.pos += chunk;
  return chunk;
}

const wide = memtype === 'i64';
const conv = (x) => (wide ? x : Number(x));
const imports = {
  env: { memory: mem },
  opencdr: {
    write: (p, n) => doWrite(p, n),
    read: (p, n) => doRead(p, n),
    reenter: (p, n) => { inst.exports.grow(1); return doWrite(p, n); },
  },
};
try {
  inst = new WebAssembly.Instance(mod, imports);
} catch (e) {
  line('link-refused: ' + e.constructor.name + ': ' + e.message.split('\n')[0]);
  process.exit(0);
}
try {
  const ex = inst.exports;
  if (action === "instantiate") { line("instantiated"); process.exit(0); }
  let r;
  if (action === 'wait') {
    const name = rest[0] === '1ms' ? 'wait_1ms' : 'wait_forever';
    r = ex[name]();
    line(`ret=${r} (${name})`);
  } else if (action === 'call-read') r = ex.read(conv(nums[0]), conv(nums[1]));
  else if (action === 'call-write') r = ex.write(conv(nums[0]), conv(nums[1]));
  else if (action === 'call-grow-write') r = ex.grow_write(Number(nums[0]), Number(nums[1]), Number(nums[2]));
  else if (action === 'call-reenter') r = ex.reenter(conv(nums[0]), conv(nums[1]));
  if (action.startsWith('call-')) {
    const out = Uint8Array.from(st.out);
    line(`ret=${r} out_len=${out.length} out_hex=${Buffer.from(out.subarray(0, 8)).toString('hex')} pages=${mem.buffer.byteLength / 65536}`);
  }
} catch (e) {
  line(`exception ${e.constructor.name}: ${e.message.split('\n')[0]} out_len=${st.out.length}`);
}
