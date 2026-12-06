//! The real verifier of the metadata tests: a stream that carries one `Meta` field, verified by the verifier module
//! through a fresh [`VerifierVm`], and the attempt parameters of a policy that permits one group.

use std::time::{Duration, Instant};

use opencdr_host::{Host, Verdict, VerifierVm};
use opencdr_ir::{AnimFrame, ColorSpace, Document, Layout, MetaField, MetaValue, Page, serialise};
use opencdr_policy::{AttemptParams, MetaGroup, MetaGroups, MetadataMode};

/// The attempt parameters of a policy that keeps the fields of `group` (Keep: the verifier checks the same field mask that external would).
///
/// # Errors
///
/// A message when the policy cannot be built or its parameters refused.
pub fn group_params(group: MetaGroup) -> Result<AttemptParams, String> {
    let policy = super::builder(opencdr_policy::Kind::Image)
        .output_format(opencdr_policy::Format::Png)
        .metadata(MetadataMode::Keep)
        .metadata_groups(MetaGroups::default().with(group).iter())
        .build()
        .map_err(|error| format!("{error:?}"))?;
    policy
        .attempt_params()
        .map_err(|error| format!("{error:?}"))
}

/// Whether the real verifier accepts a stream whose only metadata is `field = value`, under `params`.
///
/// # Errors
///
/// A message when the value is not canonical IR or the stream cannot be verified at all.
pub fn verifier_accepts(
    host: &Host,
    params: &AttemptParams,
    field: MetaField,
    value: MetaValue,
) -> Result<bool, String> {
    let entry = super::meta(field, value)?;
    let document = Document {
        metadata: vec![entry],
        pages: vec![Page {
            width: 1,
            height: 1,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![0],
            }],
        }],
    };
    let stream = serialise(&document).map_err(|error| format!("{error:?}"))?;
    let frames = super::frames_of(&stream)?;
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(60))
        .ok_or("the clock cannot hold a deadline")?;
    let mut verifier =
        VerifierVm::new(host, params, deadline).map_err(|error| error.to_string())?;
    let stepped = frames
        .iter()
        .all(|frame| verifier.step(frame) == Verdict::Accepted);
    Ok(stepped && verifier.end() == Verdict::Accepted)
}
