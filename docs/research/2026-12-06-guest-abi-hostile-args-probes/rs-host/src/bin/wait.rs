// #197 probe (scratch, not committed): can an epoch deadline or a fuel budget interrupt a blocked
// memory.atomic.wait32 on wasmtime 51.0.1? Usage:
//   wait <wasm> <none|epoch|fuel> <wait_forever|wait_1ms|spin> <defined|import>
// defined: the module defines a shared memory; import: the host supplies a 1..16 shared SharedMemory.
use std::{
    env, thread,
    time::{Duration, Instant},
};
use wasmtime::*;

fn main() -> Result<()> {
    let a: Vec<String> = env::args().collect();
    let (wasm, mode, export, src) = (&a[1], a[2].as_str(), a[3].as_str(), a[4].as_str());
    let mut cfg = Config::new();
    cfg.wasm_threads(true);
    cfg.shared_memory(true);
    cfg.epoch_interruption(mode == "epoch");
    cfg.consume_fuel(mode == "fuel");
    let engine = Engine::new(&cfg)?;
    let module = Module::from_file(&engine, wasm)?;
    let mut store = Store::new(&engine, ());
    if mode == "epoch" {
        store.set_epoch_deadline(1);
        let ticker = engine.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(10));
            ticker.increment_epoch();
        });
    }
    if mode == "fuel" {
        store.set_fuel(100_000_000)?;
    }
    let mut linker: Linker<()> = Linker::new(&engine);
    if src == "import" {
        let sm = SharedMemory::new(&engine, MemoryType::shared(1, 16)?)?;
        linker.define(&store, "env", "memory", sm)?;
    }
    let inst = linker.instantiate(&mut store, &module)?;
    let f = inst.get_typed_func::<(), i32>(&mut store, export)?;
    let t0 = Instant::now();
    let r = f.call(&mut store, ());
    let ms = t0.elapsed().as_millis();
    match r {
        Ok(v) => println!(
            "RESULT engine=wasmtime-51.0.1 mode={mode} export={export} src={src} ret={v} ms={ms}"
        ),
        Err(e) => println!(
            "RESULT engine=wasmtime-51.0.1 mode={mode} export={export} src={src} trap={} ms={ms}",
            e.root_cause().to_string().lines().next().unwrap_or("")
        ),
    }
    Ok(())
}
