//! WALL-4 (the same request gives the same bytes): the encoder is a pure function of its verified stream and its
//! options. Encoding the same stream twice, in a fresh encoder each time, gives identical files; so does encoding
//! a re-serialised copy of the same document.

mod common;

use common::{TestResult, ensure, ir_gen, run};
use opencdr_ir::{AnimFrame, Layout};

fn document_bytes(seed: u64, layout: Layout, frames: usize) -> Result<Vec<u8>, String> {
    let mut rng = ir_gen::Rng::new(seed);
    let mut animation = Vec::new();
    for index in 0..frames {
        animation.push(AnimFrame {
            delay_ms: u32::try_from(index).unwrap_or(0).saturating_mul(33),
            samples: ir_gen::samples(&mut rng, 120, 80, layout)?,
        });
    }
    ir_gen::stream(&ir_gen::single(layout, 120, 80, animation, 0))
}

#[test]
fn wall_4_the_same_still_encodes_to_the_same_bytes() -> TestResult {
    let stream = document_bytes(0x4444, Layout::Rgba8, 1)?;
    let first = run::run(run::plain(), &stream).map_err(|e| format!("{e:?}"))?;
    let second = run::run(run::plain(), &stream).map_err(|e| format!("{e:?}"))?;
    ensure(first == second, "a still must encode to identical bytes")?;
    let again = document_bytes(0x4444, Layout::Rgba8, 1)?;
    let third = run::run(run::plain(), &again).map_err(|e| format!("{e:?}"))?;
    ensure(
        first == third,
        "the same document re-serialised must encode identically",
    )
}

#[test]
fn wall_4_the_same_animation_encodes_to_the_same_bytes() -> TestResult {
    let stream = document_bytes(0x4445, Layout::GrayAlpha16, 3)?;
    let first = run::run(run::plain(), &stream).map_err(|e| format!("{e:?}"))?;
    let second = run::run(run::plain(), &stream).map_err(|e| format!("{e:?}"))?;
    ensure(first == second, "an APNG must encode to identical bytes")
}
