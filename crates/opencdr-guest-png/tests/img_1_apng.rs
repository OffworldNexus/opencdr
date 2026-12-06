//! IMG-1 and IMG-8 (an animation is written as an animated PNG, every frame and its delay intact): the APNG
//! output is read by an independent animation decoder, which checks the frame count, the play count, every
//! frame's delay and every frame's pixels.

mod common;

use common::{TestResult, ensure, ir_gen, oracle, run};
use opencdr_ir::{AnimFrame, Layout};

#[test]
fn img_8_three_frames_with_delays_decode_as_an_animation() -> TestResult {
    let (width, height, layout) = (12_u32, 9_u32, Layout::Rgba8);
    let delays = [100_u32, 250, 70_000];
    let mut rng = ir_gen::Rng::new(0x8001);
    let mut frames = Vec::new();
    for delay_ms in delays {
        frames.push(AnimFrame {
            delay_ms,
            samples: ir_gen::samples(&mut rng, width, height, layout)?,
        });
    }
    let expected: Vec<Vec<u8>> = frames.iter().map(|f| f.samples.clone()).collect();
    let stream = ir_gen::stream(&ir_gen::single(layout, width, height, frames, 2))?;
    let out =
        run::run(run::plain(), &stream).map_err(|e| format!("encode status {}", e.status()))?;
    let decoded = oracle::decode(&out)?;
    ensure(
        decoded.animation == Some((3, 2)),
        format!(
            "acTL must be 3 frames and 2 plays, found {:?}",
            decoded.animation
        ),
    )?;
    ensure(
        decoded.frames.len() == 3,
        "the decoder must see three frames",
    )?;
    for (index, (frame, pixels)) in decoded.frames.iter().zip(expected.iter()).enumerate() {
        ensure(
            frame.pixels == *pixels,
            format!("frame {index} decodes to other pixels"),
        )?;
    }
    // Delays as fractions of a second: 100 ms and 250 ms exact; 70,000 ms rounds to 7,000/100 (70 s).
    let fractions: Vec<(u16, u16)> = decoded
        .frames
        .iter()
        .map(|f| (f.delay_num, f.delay_den))
        .collect();
    ensure(
        fractions == vec![(100, 1000), (250, 1000), (7000, 100)],
        format!("the frame delays are {fractions:?}"),
    )
}

#[test]
fn img_8_a_sixteen_bit_animation_keeps_its_samples() -> TestResult {
    let (width, height, layout) = (20_u32, 10_u32, Layout::Gray16);
    let mut rng = ir_gen::Rng::new(0x8002);
    let mut frames = Vec::new();
    let mut expected = Vec::new();
    for delay_ms in [40_u32, 40] {
        let samples = ir_gen::samples(&mut rng, width, height, layout)?;
        expected.push(oracle::swap_pairs(&samples));
        frames.push(AnimFrame { delay_ms, samples });
    }
    let stream = ir_gen::stream(&ir_gen::single(layout, width, height, frames, 0))?;
    let out =
        run::run(run::plain(), &stream).map_err(|e| format!("encode status {}", e.status()))?;
    let decoded = oracle::decode(&out)?;
    ensure(
        decoded.animation == Some((2, 0)),
        "two frames, loop forever",
    )?;
    for (frame, pixels) in decoded.frames.iter().zip(expected.iter()) {
        ensure(
            frame.pixels == *pixels,
            "a 16-bit frame decodes to other samples",
        )?;
    }
    Ok(())
}
