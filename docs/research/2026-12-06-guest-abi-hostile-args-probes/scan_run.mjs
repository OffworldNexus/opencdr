// Probe code for #197 (research, not production). The V8 section scanner that runs before
// WebAssembly.Module and WebAssembly.Instance, its driver, and a --report mode. Production code is NOT this file.
// Usage: node scan_run.mjs <m32.wasm> <guest.wasm>...   (the first file is the base of the malformed set)
//        node scan_run.mjs --report <guest.wasm>...     (memory imports and defined memories; no refusal)
// Refusal texts never carry a guest-chosen string: they name this file's constants, a position, or numbers from the header.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

export const HOST = { min: 4, max: 64 };
const key = (mod, name) => JSON.stringify([mod, name]); // unambiguous for any name bytes
const EXPECTED = new Map([
  [key('env', 'memory'), 2],
  [key('opencdr', 'read'), 0],
  [key('opencdr', 'write'), 0],
  [key('opencdr', 'reenter'), 0],
]); // key -> import kind (0 function, 2 memory)
const KNOWN = new Set([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]); // every other id, 13 included, refuses

class Refuse extends Error {}
const fail = (msg) => { throw new Refuse(msg); };
const hex = (n) => '0x' + n.toString(16);

// Bounded cursor: every read is checked against the end of its section.
function cursor(buf, pos, end) {
  const c = {
    pos, end,
    byte() { if (c.pos >= end) fail('truncated: read past section end'); return buf[c.pos++]; },
    u32() {
      let value = 0, mul = 1, b, n = 0;
      do {
        if (++n > 5) fail('bad LEB128: more than 5 bytes');
        b = c.byte();
        value += (b & 0x7f) * mul;
        mul *= 128;
      } while (b & 0x80);
      if (value > 0xffffffff) fail('bad LEB128: value above 32 bits');
      return value;
    },
    name() {
      const n = c.u32();
      if (c.pos + n > end) fail('truncated: name past section end');
      c.pos += n;
      // ignoreBOM keeps a leading U+FEFF, so a BOM-prefixed name cannot equal an expected one
      return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(buf.subarray(c.pos - n, c.pos));
    },
  };
  return c;
}

const limits = (c) => { const flags = c.byte(); const min = c.u32(); const max = flags & 1 ? c.u32() : null; return { flags, min, max }; };

function importSection(c) {
  const seen = new Set();
  const count = c.u32();
  for (let i = 0; i < count; i++) {
    const at = `import #${i}`; // the position, never the guest's name
    const k = key(c.name(), c.name());
    const kind = c.byte();
    if (!EXPECTED.has(k)) fail(`${at} is outside the expected set`);
    if (EXPECTED.get(k) !== kind) fail(`${at} has kind ${kind}, expected ${EXPECTED.get(k)}`);
    if (seen.has(k)) fail(`${at} repeats an earlier import`);
    seen.add(k);
    if (kind === 0) { c.u32(); continue; } // function: type index
    const flags = c.byte(); // env.memory: the host's memory type
    if (flags & 0x02) fail(`env.memory is shared (flags ${hex(flags)})`);
    if (flags & 0x04) fail(`env.memory is memory64 (flags ${hex(flags)})`);
    if (flags & ~0x01) fail(`env.memory has unknown flags ${hex(flags)}`);
    const min = c.u32();
    const max = flags & 0x01 ? c.u32() : null;
    if (min !== HOST.min || max !== HOST.max) fail(`env.memory limits ${min}..${max} differ from the host's ${HOST.min}..${HOST.max}`);
  }
  if (c.pos !== c.end) fail('import section has trailing bytes');
}

// Returns normally when the module may be compiled and instantiated; throws Refuse otherwise.
export function scan(buf) {
  if (buf.length < 8 || buf[0] !== 0x00 || buf[1] !== 0x61 || buf[2] !== 0x73 || buf[3] !== 0x6d) fail('bad magic');
  if (buf[4] !== 1 || buf[5] !== 0 || buf[6] !== 0 || buf[7] !== 0) fail('bad version');
  const ids = new Set();
  let pos = 8;
  while (pos < buf.length) {
    const id = buf[pos];
    const head = cursor(buf, pos + 1, buf.length);
    const size = head.u32();
    const end = head.pos + size;
    if (end > buf.length) fail(`section ${id} runs past the end of the file`);
    if (!KNOWN.has(id)) fail(`unknown section id ${id}`);
    if (id !== 0 && ids.has(id)) fail(`section id ${id} appears twice`);
    ids.add(id);
    if (id === 2) importSection(cursor(buf, head.pos, end));
    if (id === 5) {
      const c = cursor(buf, head.pos, end);
      const n = c.u32();
      if (n > 0) fail(`module defines ${n} memory: the host owns the memory`);
      if (c.pos !== end) fail('memory section has trailing bytes');
    }
    pos = end;
  }
}

// What the file declares, for the record. No refusal: this is the --report mode.
export function report(buf) {
  const out = { memoryImports: [], definedMemories: [] };
  let pos = 8;
  while (pos < buf.length) {
    const id = buf[pos];
    const head = cursor(buf, pos + 1, buf.length);
    const size = head.u32();
    const c = cursor(buf, head.pos, head.pos + size);
    if (id === 2) for (let n = c.u32(); n > 0; n--) {
      const mod = c.name(), name = c.name(), kind = c.byte();
      if (kind === 0) c.u32();
      else if (kind === 2) out.memoryImports.push({ mod, name, ...limits(c) });
      else throw new Error(`import kind ${kind} not reported`);
    }
    if (id === 5) for (let n = c.u32(); n > 0; n--) out.definedMemories.push(limits(c));
    pos = c.end;
  }
  return out;
}

export function check(buf) {
  try { scan(buf); return { ok: true, reason: '' }; } catch (e) {
    return { ok: false, reason: e instanceof Refuse ? e.message : `scanner error: ${e.message}` };
  }
}

const firstLine = (e) => String((e && e.message) || e).split('\n')[0];
function compile(buf) {
  try { return { ok: true, mod: new WebAssembly.Module(buf) }; } catch (e) { return { ok: false, err: firstLine(e) }; }
}

// What V8 does with the bytes with no scanner: the compile error, or "compiles" plus the instantiation result (#220).
export function engineAlone(buf) {
  const c = compile(buf);
  if (!c.ok) return c.err;
  const mem = new WebAssembly.Memory({ initial: HOST.min, maximum: HOST.max });
  const stub = () => -1;
  try {
    new WebAssembly.Instance(c.mod, { env: { memory: mem }, opencdr: { read: stub, write: stub, reenter: stub } });
    return 'compiles; instantiates';
  } catch (e) { return `compiles; instantiation fails: ${firstLine(e)}`; }
}

// The instantiation path: scan, then compile, then instantiate with the host's own memory and stub imports.
export function runGuest(buf) {
  const gate = check(buf);
  if (!gate.ok) return { outcome: 'SCAN-REFUSED', text: gate.reason };
  const c = compile(buf);
  if (!c.ok) return { outcome: 'ENGINE-REFUSED(compile)', text: c.err };
  const mem = new WebAssembly.Memory({ initial: HOST.min, maximum: HOST.max });
  const stub = () => -1;
  try {
    const inst = new WebAssembly.Instance(c.mod, { env: { memory: mem }, opencdr: { read: stub, write: stub, reenter: stub } });
    return { outcome: 'RUNS', text: `instantiated; exports: ${Object.keys(inst.exports).join(',')}` };
  } catch (e) { return { outcome: 'ENGINE-REFUSED(link)', text: firstLine(e) }; }
}

// A module split into its sections: [{ id, raw }], raw = the section's bytes with its id and size (#220).
function split(base) {
  const out = [];
  for (let pos = 8; pos < base.length; ) {
    const head = cursor(base, pos + 1, base.length);
    const size = head.u32();
    const end = head.pos + size;
    out.push({ id: base[pos], raw: base.subarray(pos, end) });
    pos = end;
  }
  return out;
}

// Cases for a data-count section (id 12) and for a correctly placed tag section (id 13), both built from the
// base module's own sections (#220). Section bodies stay under 128 bytes, so every size is one LEB byte.
function dataCountAndTagCases(base, cat) {
  const sec = (id, ...body) => Uint8Array.from([id, body.length, ...body]);
  const parts = split(base);
  const at = (id) => parts.findIndex((s) => s.id === id);
  const build = (...list) => cat(base.subarray(0, 8), ...list);
  const raws = parts.map((s) => s.raw);
  const withBefore = (id, extra) => build(...raws.slice(0, at(id)), extra, ...raws.slice(at(id)));
  const withAfterCode = (...extra) => build(...raws, ...extra);
  const dataPassive = sec(11, 1, 0x01, 1, 0x41); // one passive segment of one byte
  const dataActive = (offsetLeb) => sec(11, 1, 0x00, 0x41, ...offsetLeb, 0x0b, 4, 0x41, 0x42, 0x43, 0x44); // active, memory 0, "ABCD"
  const typeAt = at(1), typeRaw = parts[typeAt].raw; // grow the type section by one `() -> ()` type, used by the tag
  const typeCount = typeRaw[2];
  const typeWithVoid = cat([1, typeRaw[1] + 3, typeCount + 1], typeRaw.subarray(3), [0x60, 0, 0]);
  const rawsWithVoid = raws.map((r, i) => (i === typeAt ? typeWithVoid : r));
  const tag = sec(13, 1, 0x00, typeCount); // one tag, attribute 0 (exception), type index = the new void type
  return {
    // id 12 lies or sits where it should not; the scanner does not read it, so the engine answers
    'data-count-1-no-data': withBefore(10, sec(12, 1)),
    'data-count-0-with-data': build(...raws.slice(0, at(10)), sec(12, 0), ...raws.slice(at(10)), dataPassive),
    'data-count-huge-no-data': withBefore(10, sec(12, 0xff, 0xff, 0xff, 0xff, 0x0f)), // 2^32-1
    'data-count-bad-leb': withBefore(10, sec(12, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01)),
    'data-count-after-code': withAfterCode(sec(12, 1), dataPassive),
    'data-count-twice': build(...raws.slice(0, at(10)), sec(12, 1), sec(12, 1), ...raws.slice(at(10)), dataPassive),
    // valid: the count matches a passive segment
    'data-count-matches-passive-data': build(...raws.slice(0, at(10)), sec(12, 1), ...raws.slice(at(10)), dataPassive),
    // active data on the host's imported memory: written at instantiation, inside the guest's own memory
    'active-data-in-bounds': withAfterCode(dataActive([0x00])),
    'active-data-past-host-memory': withAfterCode(dataActive([0x80, 0x80, 0x10])), // offset 4 pages = 262144, one past the end
    // id 13 in the position the engine requires (after function, table and memory; before global and export; the base has no table, memory or global section): valid for V8
    'tag-section-valid-position': build(...rawsWithVoid.slice(0, at(7)), tag, ...rawsWithVoid.slice(at(7))),
  };
}

// Hostile byte inputs built from a valid base module (in memory, so the set is reproducible).
export function malformed(base) {
  const cat = (...parts) => Uint8Array.from(parts.flatMap((p) => [...p]));
  const header = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
  const typeEnd = 8 + 2 + base[9]; // base's type section (id 1, one-byte size); the import section follows it
  const importBytes = base.subarray(typeEnd, typeEnd + 2 + base[typeEnd + 1]); // id 2, one-byte size
  const bomName = [0xef, 0xbb, 0xbf, 0x65, 0x6e, 0x76]; // U+FEFF then "env"
  const memName = [...'memory'].map((ch) => ch.charCodeAt(0));
  return {
    'truncated-20': base.subarray(0, 20),
    'truncated-half': base.subarray(0, Math.floor(base.length / 2)),
    'bad-leb-import-size': cat(base.subarray(0, 8), [0x02, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01, 0x00]),
    'custom-section': cat(base, [0x00, 8, 4, 0x6f, 0x63, 0x64, 0x72, 1, 2, 3]), // valid: runs
    'unknown-section-13': cat(base, [0x0d, 0x01, 0x00]),
    'duplicate-import-section': cat(base, importBytes),
    'unexpected-import': cat(header, [0x02, 0x07, 0x01, 0x01, 0x78, 0x01, 0x79, 0x00, 0x00]), // import "x"."y"
    'bom-import-module': cat(header, [0x02, 0x13, 0x01, 0x06, ...bomName, 0x06, ...memName, 0x02, 0x01, 0x04, 0x40]),
    ...dataCountAndTagCases(base, cat),
  };
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  const args = process.argv.slice(2);
  console.log(`# node ${process.version}, V8 ${process.versions.v8}`);
  if (args[0] === '--report') {
    for (const f of args.slice(1)) console.log(`${path.basename(f)}\t${JSON.stringify(report(fs.readFileSync(f)))}`);
  } else {
    if (args.length === 0) { console.error('usage: node scan_run.mjs <m32.wasm> <guest.wasm>... | --report <guest.wasm>...'); process.exit(2); }
    for (const f of args) {
      const r = runGuest(fs.readFileSync(f));
      console.log(`${path.basename(f)}\t${r.outcome}\t${r.text}`);
    }
    for (const [name, buf] of Object.entries(malformed(fs.readFileSync(args[0])))) {
      const r = runGuest(buf);
      console.log(`malformed:${name}\t${r.outcome}\t${r.text}\tengine-alone: ${engineAlone(buf)}`);
    }
  }
}
