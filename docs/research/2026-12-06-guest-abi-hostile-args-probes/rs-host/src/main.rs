// t99 Rust host. Usage:
//   t99 <wasm> <variant> <action> <threads on|off> <memory64 on|off> <refuse on|off> [args...]
// variant: naive | naive-sum | checked32 | checked64 | cached
// action : call-read <ptr> <cap> | call-write <ptr> <len> | call-grow-write <pages> <ptr> <len>
//          | call-reenter <ptr> <len> | shared-wait <forever|1ms>
use std::env;
use wasmtime::Result;
use wasmtime::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum V {
    Naive,
    NaiveSum,
    Checked32,
    Checked64,
    Cached,
}

struct St {
    input: Vec<u8>,
    pos: usize,
    out: Vec<u8>,
    v: V,
    cached: u64,
    mem: Option<Memory>,
}

fn size_now(c: &Caller<'_, St>) -> u64 {
    let st = c.data();
    if st.v == V::Cached {
        st.cached
    } else {
        st.mem.unwrap().data_size(c) as u64
    }
}

// One write-to-host (guest -> host) under the chosen variant. raw_* are the guest values sign-extended.
fn do_write(c: &mut Caller<'_, St>, raw_p: i64, raw_n: i64) -> i32 {
    let mem = c.data().mem.unwrap();
    match c.data().v {
        V::Naive => {
            let off = raw_p as usize;
            let mut buf = vec![0u8; raw_n as usize]; // alloc before check: panics on negative length
            if mem.read(&*c, off, &mut buf).is_err() {
                return -1;
            }
            c.data_mut().out.extend_from_slice(&buf);
            buf.len() as i32
        }
        V::NaiveSum => {
            let (p, n) = (raw_p as usize, raw_n as usize);
            let size = mem.data_size(&*c) as u64;
            if p.wrapping_add(n) as u64 > size {
                return -1;
            }
            let end = p.wrapping_add(n);
            let data = mem.data(&*c);
            let piece = data[p..end].to_vec(); // panics when p > end (wrapped)
            c.data_mut().out.extend_from_slice(&piece);
            piece.len() as i32
        }
        V::Checked32 | V::Cached => {
            let size = size_now(c);
            let (p, n) = ((raw_p as u32) as u64, (raw_n as u32) as u64);
            if p + n > size {
                return -1;
            }
            let mut buf = vec![0u8; n as usize];
            mem.read(&*c, p as usize, &mut buf).unwrap();
            c.data_mut().out.extend_from_slice(&buf);
            n as i32
        }
        V::Checked64 => {
            let size = mem.data_size(&*c) as u64;
            let (p, n) = (raw_p as u64, raw_n as u64);
            let end = match p.checked_add(n) {
                Some(e) => e,
                None => return -1,
            };
            if end > size {
                return -1;
            }
            let mut buf = vec![0u8; n as usize];
            mem.read(&*c, p as usize, &mut buf).unwrap();
            c.data_mut().out.extend_from_slice(&buf);
            n as i32
        }
    }
}

// One read (host -> guest) under the chosen variant.
fn do_read(c: &mut Caller<'_, St>, raw_p: i64, raw_n: i64) -> i32 {
    let mem = c.data().mem.unwrap();
    let remaining = c.data().input.len() - c.data().pos;
    let v = c.data().v;
    let (chunk, p) = match v {
        V::Naive => {
            let chunk = (raw_n.max(0) as usize).min(remaining);
            (chunk, raw_p as usize)
        }
        V::NaiveSum => {
            let chunk = (raw_n.max(0) as usize).min(remaining);
            let p = raw_p as usize;
            let size = mem.data_size(&*c) as u64;
            if p.wrapping_add(chunk) as u64 > size {
                return -1;
            }
            let end = p.wrapping_add(chunk);
            let pos = c.data().pos;
            let input = c.data().input[pos..pos + chunk].to_vec();
            let data = mem.data_mut(&mut *c);
            data[p..end].copy_from_slice(&input); // panics when p > end (wrapped)
            c.data_mut().pos += chunk;
            return chunk as i32;
        }
        V::Checked32 | V::Cached => {
            let size = size_now(c);
            let chunk = ((raw_n as u32) as u64).min(remaining as u64) as usize;
            let p = (raw_p as u32) as u64;
            if p + chunk as u64 > size {
                return -1;
            }
            (chunk, p as usize)
        }
        V::Checked64 => {
            let size = mem.data_size(&*c) as u64;
            let chunk = (raw_n as u64).min(remaining as u64) as usize;
            let p = raw_p as u64;
            match p.checked_add(chunk as u64) {
                Some(e) if e <= size => {}
                _ => return -1,
            }
            (chunk, p as usize)
        }
    };
    let pos = c.data().pos;
    let input = c.data().input[pos..pos + chunk].to_vec();
    if mem.write(&mut *c, p, &input).is_err() {
        return -1;
    }
    c.data_mut().pos += chunk;
    chunk as i32
}

fn link(linker: &mut Linker<St>, m64: bool) -> Result<()> {
    if m64 {
        linker.func_wrap(
            "opencdr",
            "write",
            |mut c: Caller<'_, St>, p: i64, n: i64| do_write(&mut c, p, n),
        )?;
        linker.func_wrap(
            "opencdr",
            "read",
            |mut c: Caller<'_, St>, p: i64, n: i64| do_read(&mut c, p, n),
        )?;
    } else {
        linker.func_wrap(
            "opencdr",
            "write",
            |mut c: Caller<'_, St>, p: i32, n: i32| do_write(&mut c, p as i64, n as i64),
        )?;
        linker.func_wrap(
            "opencdr",
            "read",
            |mut c: Caller<'_, St>, p: i32, n: i32| do_read(&mut c, p as i64, n as i64),
        )?;
        // re-entrant: the host grows memory by calling the guest's export, then does a write
        linker.func_wrap(
            "opencdr",
            "reenter",
            |mut c: Caller<'_, St>, p: i32, n: i32| -> i32 {
                let grow = c
                    .get_export("grow")
                    .expect("grow export")
                    .into_func()
                    .unwrap();
                let mut r = [Val::I32(0)];
                grow.call(&mut c, &[Val::I32(1)], &mut r)
                    .expect("re-entrant grow");
                do_write(&mut c, p as i64, n as i64)
            },
        )?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let a: Vec<String> = env::args().collect();
    let (wasm, variant, action) = (&a[1], &a[2], &a[3]);
    let (threads, shared_on, m64_on, refuse) =
        (a[4] != "off", a[4] == "shared", a[5] == "on", a[6] == "on");
    let rest: Vec<String> = a[7..].to_vec();
    let args: Vec<i64> = rest.iter().filter_map(|s| s.parse().ok()).collect();
    let own = variant == "own32"; // checked32 semantics, memory built from the host's Limits (4..64)
    let v = match variant.as_str() {
        "naive" => V::Naive,
        "naive-sum" => V::NaiveSum,
        "checked32" | "own32" => V::Checked32,
        "checked64" => V::Checked64,
        "cached" => V::Cached,
        _ => panic!("variant"),
    };
    let mut cfg = Config::new();
    cfg.wasm_threads(threads);
    cfg.shared_memory(shared_on);
    cfg.wasm_memory64(m64_on);
    let engine = Engine::new(&cfg)?;
    let module = match Module::from_file(&engine, wasm) {
        Ok(m) => m,
        Err(e) => {
            println!(
                "RESULT compile-refused: {}",
                e.to_string().lines().next().unwrap_or("")
            );
            return Ok(());
        }
    };
    if action == "validate" {
        for i in module.imports() {
            let kind = match i.ty() {
                ExternType::Memory(m) => {
                    format!("memory is_64={} is_shared={}", m.is_64(), m.is_shared())
                }
                _ => "func".to_string(),
            };
            println!("IMPORT {}::{} {}", i.module(), i.name(), kind);
        }
        for e in module.exports() {
            println!("EXPORT {}", e.name());
        }
        let res = module.resources_required();
        println!("RES num_memories={} max_initial_memory_size={:?}", res.num_memories, res.max_initial_memory_size);
        println!("RESULT validated");
        return Ok(());
    }
    let mut store = Store::new(
        &engine,
        St {
            input: vec![0x5a; 10000],
            pos: 0,
            out: vec![],
            v,
            cached: 0,
            mem: None,
        },
    );
    let mut linker: Linker<St> = Linker::new(&engine);
    let mut m64 = false;
    let mut shared_mem: Option<SharedMemory> = None;
    for imp in module.imports() {
        if let ExternType::Memory(mt) = imp.ty() {
            m64 = mt.is_64();
            if refuse && (mt.is_64() || mt.is_shared()) {
                println!(
                    "RESULT refused-at-instantiation: env.memory is_64={} is_shared={}",
                    mt.is_64(),
                    mt.is_shared()
                );
                return Ok(());
            }
            let mt = if own {
                MemoryType::new(4, Some(64))?
            } else {
                mt.clone()
            };
            if mt.is_shared() {
                let sm = SharedMemory::new(&engine, mt)?;
                shared_mem = Some(sm.clone());
                linker.define(&store, "env", "memory", sm)?;
            } else {
                let mem = Memory::new(&mut store, mt)?;
                store.data_mut().mem = Some(mem);
                store.data_mut().cached = mem.data_size(&store) as u64;
                linker.define(&store, "env", "memory", mem)?;
            }
        }
    }
    link(&mut linker, m64)?;
    if action == "instantiate" {
        let _inst = linker.instantiate(&mut store, &module)?;
        println!("RESULT instantiated");
        return Ok(());
    }
    if shared_mem.is_some() || action == "defined-wait" {
        // shared import, or a module that defines its own memory (no import at all)
        let inst = linker.instantiate(&mut store, &module)?;
        let name = if rest.first().map(|s| s.as_str()) == Some("1ms") {
            "wait_1ms"
        } else {
            "wait_forever"
        };
        let f = inst.get_typed_func::<(), i32>(&mut store, name)?;
        let r = f.call(&mut store, ())?;
        println!("RESULT ret={r} ({name})");
        return Ok(());
    }
    let inst = linker.instantiate(&mut store, &module)?;
    let ret: Result<i32> = match action.as_str() {
        "call-read" | "call-write" => {
            let name = if action == "call-read" {
                "read"
            } else {
                "write"
            };
            let f = inst.get_func(&mut store, name).unwrap();
            let (p, n) = (args[0], args[1]);
            let mut r = [Val::I32(0)];
            let params = if m64 {
                [Val::I64(p), Val::I64(n)]
            } else {
                [Val::I32(p as i32), Val::I32(n as i32)]
            };
            f.call(&mut store, &params, &mut r)
                .map(|_| r[0].unwrap_i32())
        }
        "call-grow-write" => {
            let f = inst.get_func(&mut store, "grow_write").unwrap();
            let mut r = [Val::I32(0)];
            f.call(
                &mut store,
                &[
                    Val::I32(args[0] as i32),
                    Val::I32(args[1] as i32),
                    Val::I32(args[2] as i32),
                ],
                &mut r,
            )
            .map(|_| r[0].unwrap_i32())
        }
        "call-reenter" => {
            let f = inst.get_func(&mut store, "reenter").unwrap();
            let mut r = [Val::I32(0)];
            f.call(
                &mut store,
                &[Val::I32(args[0] as i32), Val::I32(args[1] as i32)],
                &mut r,
            )
            .map(|_| r[0].unwrap_i32())
        }
        _ => panic!("action"),
    };
    let mem = store.data().mem.unwrap();
    let pages = mem.size(&store);
    let out = store.data().out.clone();
    match ret {
        Ok(r) => println!(
            "RESULT ret={r} out_len={} out_hex={} pages={pages}",
            out.len(),
            hex(&out)
        ),
        Err(e) => println!(
            "RESULT trap/err: {} out_len={} pages={pages}",
            e.root_cause().to_string().lines().next().unwrap_or(""),
            out.len()
        ),
    }
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for l in s.lines().filter(|l| l.starts_with("VmHWM")) {
            println!("{l}");
        }
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().take(8).map(|x| format!("{:02x}", x)).collect()
}
