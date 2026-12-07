//! WALL-4 (the output depends on the verified IR alone): two runs over the same stream write the same bytes.

mod common;

use common::*;

#[test]
fn wall_4_two_runs_over_one_stream_write_the_same_bytes() -> TestResult {
    for layout in [Layout::Gray8, Layout::Rgb8] {
        let samples = gradient(layout, 37, 21);
        let stream = ir_gen::stream(&document_of(layout, 37, 21, samples))?;
        let first = encode_stream(&stream, 80, EncoderOptions::new(false, false))
            .map_err(|error| format!("status {}", error.status()))?;
        let second = encode_stream(&stream, 80, EncoderOptions::new(false, false))
            .map_err(|error| format!("status {}", error.status()))?;
        if first != second {
            return Err(format!("{layout:?}: two runs wrote different bytes"));
        }
    }
    Ok(())
}
