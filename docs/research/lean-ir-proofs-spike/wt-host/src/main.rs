// Spike host (wasmtime, native): runs opencdr_verify (fresh instance per document) under the shipped settings.
//  - fuel metering on, bulk-memory disabled (the module contains none; the engine enforces it);
//  - a StoreLimits resource limiter caps linear memory at the module's own 917,504 bytes;
//  - a FRESH instance per document (a fresh VM per document, as the charter requires);
//  - every trap, fuel exhaustion or host-level error is mapped to a rejection and the instance is dropped.
//    No `?` propagates a guest trap: the process never aborts because of a document.
use wasmtime::*;

const INBUF: usize = 64 * 1024;
const FUEL_PER_DOCUMENT: u64 = 10_000_000;

/// The host's verdict for one document.
enum Verdict {
    Outcome(i32, u64),
    /// Host-side rejection with the reason; the instance was dropped.
    HostRejected(String),
}

fn run_once(engine: &Engine, module: &Module, bytes: &[u8], fuel: u64) -> Verdict {
    if bytes.len() > INBUF {
        return Verdict::HostRejected("input larger than the guest buffer".into());
    }
    let limits = StoreLimitsBuilder::new().memory_size(917_504).build();
    let mut store = Store::new(engine, limits);
    store.limiter(|l| l);
    if store.set_fuel(fuel).is_err() {
        return Verdict::HostRejected("fuel setup failed".into());
    }
    let instance = match Instance::new(&mut store, module, &[]) {
        Ok(i) => i,
        Err(e) => return Verdict::HostRejected(format!("instantiate: {e}")),
    };
    let result = (|| -> wasmtime::Result<i32> {
        let input = instance.get_typed_func::<(), i32>(&mut store, "opencdr_input")?;
        let verify = instance.get_typed_func::<i32, i32>(&mut store, "opencdr_verify")?;
        let mem = instance
            .get_memory(&mut store, "memory")
            .expect("memory export");
        let base = input.call(&mut store, ())? as usize;
        mem.write(&mut store, base, bytes)?;
        verify.call(&mut store, bytes.len() as i32)
    })();
    match result {
        Ok(code) => Verdict::Outcome(code, fuel - store.get_fuel().unwrap_or(fuel)),
        Err(e) => match e.downcast_ref::<Trap>() {
            Some(t) => Verdict::HostRejected(format!("guest trap: {t}")),
            None => Verdict::HostRejected(format!("host error: {e}")),
        },
    }
}

fn show(name: &str, v: Verdict) {
    match v {
        Verdict::Outcome(code, used) => println!("{name:18} outcome={code:<6} fuel_used={used}"),
        Verdict::HostRejected(why) => println!("{name:18} HOST-REJECTED: {why}"),
    }
}

fn main() -> wasmtime::Result<()> {
    let path = std::env::args().nth(1).expect("usage: wt_host <module.wasm>");
    let mut cfg = Config::new();
    cfg.consume_fuel(true);
    cfg.wasm_bulk_memory(false);
    let engine = Engine::new(&cfg)?;
    let module = Module::from_file(&engine, &path)?;

    // The same documents as wasm/cases.mjs, with the outcome the native binary gives (expected).
    let frames = |n: usize| -> Vec<u8> { (0..n).flat_map(|i| [1 + (i % 2) as u8, (i % 128) as u8]).collect() };
    let u32le = |n: u32| n.to_le_bytes().to_vec();
    let big64k = [u32le(1024), frames(1024), vec![0u8; 65536 - 4 - 2048]].concat();
    let cases: Vec<(&str, Vec<u8>, i32)> = vec![
        ("valid2", [u32le(2), vec![1, 5, 2, 7]].concat(), 2),
        ("badTag", [u32le(1), vec![9, 128]].concat(), -3),
        ("nonCanonical", [u32le(1), vec![1, 128]].concat(), -4),
        ("truncatedHeader", vec![1, 0], -1),
        ("truncatedFrame", u32le(1), -1),
        ("trailing", [u32le(0), vec![7]].concat(), -5),
        ("tooMany", u32le(2049), -2),
        ("empty", vec![], -1),
        ("headerFF", vec![255, 255, 255, 255], -2),
        ("headerBit31", vec![0, 0, 0, 128], -2),
        ("headerBit24", vec![0, 0, 0, 1], -2),
        ("headerLow16", vec![255, 255, 0, 0], -2),
        ("max1024", [u32le(1024), frames(1024)].concat(), 1024),
        ("zeroFrames", u32le(0), 0),
        ("big64k", big64k, -5),
        ("oversize", vec![0u8; INBUF + 1], -1000),
    ];
    let mut agree = 0;
    for (name, bytes, expect) in &cases {
        match run_once(&engine, &module, bytes, FUEL_PER_DOCUMENT) {
            Verdict::Outcome(code, used) => {
                let ok = code == *expect;
                if ok { agree += 1; }
                println!("{name:18} outcome={code:<6} expected={expect:<6} fuel_used={used:<8} {}", if ok { "OK" } else { "MISMATCH" });
            }
            Verdict::HostRejected(why) => {
                println!("{name:18} HOST-REJECTED ({why}) expected={expect} {}", if *expect == -1000 { "OK" } else { "MISMATCH" });
                if *expect == -1000 { agree += 1; }
            }
        }
    }
    println!("agree {agree}/{}", cases.len());

    // Hostile resource cases: the host must report a rejection, not abort.
    for (name, bytes, fuel) in [
        ("max1024 fuel=50k", [u32le(1024), frames(1024)].concat(), 50_000u64),
        ("valid2 fuel=100", [u32le(2), vec![1, 5, 2, 7]].concat(), 100u64),
    ] {
        show(name, run_once(&engine, &module, &bytes, fuel));
    }
    Ok(())
}
