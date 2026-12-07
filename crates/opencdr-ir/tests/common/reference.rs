//! Replays one golden vector through the reference verifier, frame by frame, and reports the first disagreement with
//! its hand-written verdict. The frame the step sees is the whole frame, its head is its first `min(len, 4096)` bytes,
//! exactly as the host hands them over (`vectors::head_of`).

use opencdr_ir::reference::{ReferenceVerifier, State};
use opencdr_ir::vectors::{Expect, Vector, head_of};

/// Replays `vector`. `Ok` when every frame gets the verdict the vector names, with the refusal (if any) at exactly
/// its index, and the end check agrees; otherwise the first disagreement.
pub fn replay(vector: &Vector) -> Result<(), String> {
    let mut state = State::start();
    for (index, frame) in vector.frames.iter().enumerate() {
        let refused = vector.expect == Expect::RefuseAtFrame(index);
        let len = u64::try_from(frame.len()).map_err(|error| error.to_string())?;
        match (
            ReferenceVerifier::step(&vector.params, &state, head_of(frame), len),
            refused,
        ) {
            (Some(next), false) => state = next,
            (None, true) => return Ok(()),
            (Some(_), true) => return Err(format!("frame {index} accepted, expected a refusal")),
            (None, false) => return Err(format!("frame {index} refused, expected acceptance")),
        }
    }
    let complete = ReferenceVerifier::end(&vector.params, &state);
    match vector.expect {
        Expect::Accept if complete => Ok(()),
        Expect::Accept => Err("the stream ends without a complete document".to_owned()),
        Expect::RefuseAtEnd if !complete => Ok(()),
        Expect::RefuseAtEnd => Err("end accepted, expected a refusal at the end".to_owned()),
        Expect::RefuseAtFrame(index) => Err(format!("no refusal at frame {index}")),
    }
}
