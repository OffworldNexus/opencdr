//! RES-4 end to end (ADR-0003 decision 10): a real incompressible 1024 × 1024 RGBA8 PNG disarms under a policy that names no
//! budget, through the real identify, decoder, verifier and encoder VMs, and each VM's measured usage (the host's own
//! diagnostics) is below the generated default cap of that VM's kind. The picture is seeded noise in a stored file: nothing
//! in it compresses, so it is the largest work the picture size can ask of the decoder's inflate.

use opencdr_host::testkit::TestResult;
use opencdr_host::testkit::ladder::{Case, Content, InputLayout, png_host};
use opencdr_policy::resource::generated_defaults;
use opencdr_policy::{Format, Kind, Policy};

#[test]
fn res_4_a_1024_incompressible_rgba8_png_disarms_under_the_generated_defaults() -> TestResult {
    let png = Case::new(
        "defaults-1024",
        (1024, 1024),
        InputLayout::Rgba8,
        Content::Noise,
    )
    .png()?;
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|error| format!("{error:?}"))?
        .with_default_limits();
    let host = png_host()?;
    host.disarm(&png, &policy).map_err(|rejected| {
        format!(
            "the generated defaults refused the picture: {}",
            rejected.render()
        )
    })?;

    let run = host.last_run();
    let defaults = generated_defaults();
    let memory_cap = defaults.max_memory.ok_or("max_memory is not generated")?;
    let fuel_cap = defaults.max_fuel.ok_or("max_fuel is not generated")?;
    for (vm, usage) in [
        ("decoder", run.decoder),
        ("verifier", run.verifier),
        ("encoder", run.encoder),
    ] {
        assert!(
            usage.memory_bytes < memory_cap,
            "the {vm} used {} bytes of memory, not below the default {memory_cap}",
            usage.memory_bytes
        );
        assert!(
            usage.fuel < fuel_cap,
            "the {vm} used {} fuel units, not below the default {fuel_cap}",
            usage.fuel
        );
    }
    Ok(())
}
