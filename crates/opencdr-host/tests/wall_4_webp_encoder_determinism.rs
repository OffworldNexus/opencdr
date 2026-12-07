//! WALL-4 (identical runs, identical bytes) and GO-1 (the module is the native writer) on the real WebP encoder module (#30).
//! Every fixture is run twice on fresh VMs, and the two runs must be the same bytes; the module's bytes must equal the native
//! writer's bytes; and the native bytes must hash to the golden SHA-256 this build's pinned codecs produce. A change to a
//! pinned codec, to the guards or to the writer's layout changes a golden value: that is a decision to record, never a value to
//! refresh silently.

mod common;

use common::webp::{QUALITY, gradient, native_webp, noise, still, webp_host};
use common::{TestResult, encoder_limits};
use opencdr_host::Host;
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::Format;
use opencdr_testkit::{ir_gen, webp};

/// One fixed picture: its layout and size, its samples, its request and the golden SHA-256 of its native bytes.
struct Fixture {
    name: &'static str,
    layout: Layout,
    width: u32,
    height: u32,
    samples: Vec<u8>,
    lossless: bool,
    quality: i32,
    golden: &'static str,
}

/// The seven fixtures: lossy at qualities 30, 70, 75, 90 and 100, lossless in RGB8 and RGBA8, and alpha in both lossy
/// and lossless. The first three are the pinned goldens of the writer's own tests.
fn fixtures() -> Result<Vec<Fixture>, String> {
    Ok(vec![
        Fixture {
            name: "lossy RGB gradient 33x17 at quality 75",
            layout: Layout::Rgb8,
            width: 33,
            height: 17,
            samples: gradient(33, 17, false),
            lossless: false,
            quality: QUALITY,
            golden: "37d37399839de041367bba5ec29166b957c97ffc110c8d9b067af17f85965f72",
        },
        Fixture {
            name: "lossless RGBA gradient-alpha 31x31",
            layout: Layout::Rgba8,
            width: 31,
            height: 31,
            samples: gradient(31, 31, true),
            lossless: true,
            quality: 0,
            golden: "735dff08a63cc35cda6904da607a8a2104ef62602d881ecc407c2f382efcc847",
        },
        Fixture {
            name: "lossy RGBA gradient-alpha 17x16 at quality 90",
            layout: Layout::Rgba8,
            width: 17,
            height: 16,
            samples: gradient(17, 16, true),
            lossless: false,
            quality: 90,
            golden: "a1b052d9124bd87395cd25b719e2df6d7960cca93efdb1c46422740dd28e28bb",
        },
        Fixture {
            name: "lossy RGB noise 64x48 at quality 30",
            layout: Layout::Rgb8,
            width: 64,
            height: 48,
            samples: noise(Layout::Rgb8, 64, 48, 41)?,
            lossless: false,
            quality: 30,
            golden: "253bdfe263177c80ff5388c356ad1378f7d1dea867885bda0574df6662393fdb",
        },
        Fixture {
            name: "lossy RGB gradient 64x48 at quality 100",
            layout: Layout::Rgb8,
            width: 64,
            height: 48,
            samples: gradient(64, 48, false),
            lossless: false,
            quality: 100,
            golden: "e4937aee8b59afb71c2dca8952ebf606862cc723f624728175ab9ab53fb2536a",
        },
        Fixture {
            name: "lossless RGB noise 40x25",
            layout: Layout::Rgb8,
            width: 40,
            height: 25,
            samples: noise(Layout::Rgb8, 40, 25, 43)?,
            lossless: true,
            quality: 0,
            golden: "6027eb71526ed1abd904ca828b586dbabd2923220d9240f75449e976939caa86",
        },
        Fixture {
            name: "lossy RGBA gradient-alpha 40x25 at quality 70",
            layout: Layout::Rgba8,
            width: 40,
            height: 25,
            samples: gradient(40, 25, true),
            lossless: false,
            quality: 70,
            golden: "d06fa7c8807650ebbf7046653306044b749ca0c1a840e1630561bd5b94e578c5",
        },
    ])
}

/// One run of the module over `fixture`'s still: a fresh VM, the stream served, the bytes it wrote.
fn module_run(host: &Host, fixture: &Fixture, stream: &[u8]) -> Result<Vec<u8>, String> {
    let options = EncoderOptions::new(fixture.lossless, false);
    host.encode_ir_at(
        Format::Webp,
        fixture.quality,
        options,
        stream,
        &encoder_limits(64 << 20, 512 << 20),
    )
    .map(|encoded| encoded.bytes)
    .map_err(|rejected| {
        format!(
            "{}: the encoder run was refused: {:?}",
            fixture.name,
            rejected.code()
        )
    })
}

/// The canonical stream of `fixture`'s still.
fn stream_of(fixture: &Fixture) -> Result<Vec<u8>, String> {
    ir_gen::stream(&still(
        fixture.layout,
        fixture.width,
        fixture.height,
        fixture.samples.clone(),
    ))
}

#[test]
fn wall_4_identical_runs_give_identical_bytes_and_the_golden_hashes() -> TestResult {
    let host = webp_host()?;
    let mut problems = Vec::new();
    for fixture in fixtures()? {
        let stream = stream_of(&fixture)?;
        let first = module_run(&host, &fixture, &stream)?;
        let second = module_run(&host, &fixture, &stream)?;
        if first != second {
            problems.push(format!("{}: two runs gave different bytes", fixture.name));
            continue;
        }
        let digest = webp::sha256_hex(&first);
        if digest != fixture.golden {
            problems.push(format!(
                "{}: sha256 {digest}, golden {:?}",
                fixture.name, fixture.golden
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[test]
fn wall_4_the_webp_module_writes_the_native_writers_bytes() -> TestResult {
    let host = webp_host()?;
    for fixture in fixtures()? {
        let stream = stream_of(&fixture)?;
        let native = native_webp(
            fixture.quality,
            EncoderOptions::new(fixture.lossless, false),
            &stream,
        )?;
        let module = module_run(&host, &fixture, &stream)?;
        if module != native {
            return Err(format!(
                "{}: the module wrote {} bytes, the native writer {}, and they differ",
                fixture.name,
                module.len(),
                native.len()
            ));
        }
    }
    Ok(())
}
