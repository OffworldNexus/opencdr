//! `Host::disarm`: the alternatives loop (ADR-0001 decision 11, design §4.1 "Alternatives"). A list of
//! alternatives is walked in order. Before an alternative's decoder can run, four prechecks may refuse it
//! without a decoder VM, in this order: its input-size cap; the identify run's verdict under the
//! alternative's policy (`opencdr-policy`'s `identify_refusal`); the policy alone (`attempt_params`, which
//! is `output_refusal` and the colour-depth rule); and the skip facts an earlier attempt's decoder status
//! established (`fact_of` and `skip_refusal`). Only an alternative that passes all four runs a full
//! attempt, with fresh VMs and buffers and its own budgets. The first alternative that ends `Disarmed`
//! wins. Every refusal is built from `opencdr-policy`'s tables: this module decides the order and the
//! bookkeeping, never the policy.
//!
//! Worst case: one identify run, then one full attempt per alternative, one after another. The peak memory
//! of a document is the largest alternative's, since each attempt drops its VMs before the next starts.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::Arc;

use opencdr_ir::ColorSpace;
use opencdr_policy::{
    Alternative, Alternatives, EarlierFact, Format, Gamut, Mapping, Matched, Policy, Reason,
    Rejected, SourceColour, UsageError, identify_refusal, input_bytes_refusal, row_for_id,
    skip_refusal,
};

use crate::attempt::{AttemptOutcome, Plan, Route};
use crate::config::EncoderInfo;
use crate::host::Host;
use crate::identify::IdentifyOutcome;
use crate::link::Link;
use crate::outcome::internal_rejection;

/// One disarmed document: the only bytes a caller may release, and what produced them.
///
/// The decoder's fields (`fitted`, `background_applied` and the colour report) are its own account, checked only
/// for coherence with the policy; the verifier checks `color_space`, `pages` and the layout, and `encoder` comes
/// from the host's pin table (ADR-0002 decisions 3 and 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disarmed {
    /// The encoder's output bytes.
    pub bytes: Vec<u8>,
    /// The format the output is written in (the winning alternative's output format).
    pub format: Format,
    /// The alternative that produced it: its 1-based position and its effective name.
    pub matched: Matched,
    /// Whether the decoder reported that it composited alpha onto the background (status 9).
    pub background_applied: bool,
    /// Whether the decoder fitted a page to its box (the result says it was resized).
    pub fitted: bool,
    /// The metadata fields of the chosen groups that the decoder read and dropped because their value was not plain
    /// text or out of range (its own account, checked only against the verified metadata count: `0` when none).
    pub metadata_dropped: u8,
    /// The pages of the output, from the image headers the verifier accepted, in order.
    pub pages: Vec<PageInfo>,
    /// The output's colour space, from the verified image headers.
    pub color_space: ColorSpace,
    /// The source colour the decoder read, or `None` when the pages differ.
    pub source_color_space: Option<SourceColour>,
    /// Whether the input had no colour information and was read as sRGB.
    pub source_color_assumed: bool,
    /// The tone mapping the decoder applied, if any. Always absent in 0.1.x, where no mapping runs (owner decision #258).
    pub tone_mapping_applied: Option<Mapping>,
    /// The gamut mapping the decoder applied, if any.
    pub gamut_mapping_applied: Option<Gamut>,
    /// The encoder that wrote the output: its name and pinned version.
    pub encoder: EncoderInfo,
}

/// One page of a disarmed document, as its verified image header declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageInfo {
    /// The page's fitted width in pixels.
    pub width: u32,
    /// The page's fitted height in pixels.
    pub height: u32,
    /// The frames the page declares: one for a still image.
    pub frames: u32,
}

/// What [`Host::disarm`] takes as its alternatives: a list (`&Alternatives`) or one policy (`&Policy`, a
/// list of one). Rust has no overloading, so the two spellings share this trait.
pub trait AsAlternatives {
    /// The list of alternatives, in the order they are tried.
    ///
    /// # Errors
    ///
    /// The usage error of a slice that is not a valid list (no policy, more than eight, or two of one effective
    /// name). A list built with [`Alternatives::new`] or a single policy never fails.
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError>;
}

impl AsAlternatives for Alternatives {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        Ok(Cow::Borrowed(self))
    }
}

impl AsAlternatives for Policy {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        Ok(Cow::Owned(Alternatives::one(self.clone())))
    }
}

impl AsAlternatives for [Policy] {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        Alternatives::new(self.to_vec()).map(Cow::Owned)
    }
}

impl<const N: usize> AsAlternatives for [Policy; N] {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        self.as_slice().as_alternatives()
    }
}

impl AsAlternatives for Vec<Policy> {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        self.as_slice().as_alternatives()
    }
}

impl<T: AsAlternatives + ?Sized> AsAlternatives for &T {
    fn as_alternatives(&self) -> Result<Cow<'_, Alternatives>, UsageError> {
        (**self).as_alternatives()
    }
}

/// What the loop has learnt about the document so far: the identify run (made lazily, once) and the skip
/// facts that earlier attempts' decoders established.
#[derive(Default)]
struct Walk {
    identified: Option<IdentifyOutcome>,
    facts: Vec<EarlierFact>,
}

impl Walk {
    /// The identify run's verdict. It runs the first time an alternative reaches it, and never again.
    fn identify(&mut self, host: &Host, input: &Arc<[u8]>) -> &IdentifyOutcome {
        self.identified.get_or_insert_with(|| host.identify(input))
    }
}

impl Host {
    /// Disarms `input` under `alternatives`: the first alternative whose attempt ends `Disarmed` wins. Pass
    /// `&Alternatives` for a list or `&Policy` for one policy.
    ///
    /// # Errors
    ///
    /// For a list of one, that alternative's own rejection, unchanged. For a longer list, one
    /// `no-alternative-accepted` whose `reasons` hold one entry per alternative, in order. Input bytes never
    /// appear in a rejection.
    pub fn disarm(
        &self,
        input: &[u8],
        alternatives: impl AsAlternatives,
    ) -> Result<Disarmed, Box<Rejected>> {
        let list = alternatives
            .as_alternatives()
            .map_err(|error| Box::new(Rejected::usage(&error)))?;
        #[cfg(any(test, feature = "testkit"))]
        self.counters.reset_run();
        // The one copy of the document of this call, shared by every alternative's attempt.
        let shared: Arc<[u8]> = Arc::from(input);
        let mut walk = Walk::default();
        if let [only] = list.as_slice() {
            return self.alternative(&shared, only, &mut walk);
        }
        let mut reasons = Vec::with_capacity(list.as_slice().len());
        for alternative in list.iter() {
            match self.alternative(&shared, alternative, &mut walk) {
                Ok(disarmed) => return Ok(disarmed),
                Err(rejected) => {
                    reasons.push(Reason::new(
                        alternative.position(),
                        alternative.name(),
                        &rejected,
                    ));
                }
            }
        }
        Err(Box::new(Rejected::no_alternative(reasons)))
    }

    /// One alternative: its prechecks, then its attempt.
    fn alternative(
        &self,
        shared: &Arc<[u8]>,
        alternative: &Alternative,
        walk: &mut Walk,
    ) -> Result<Disarmed, Box<Rejected>> {
        let policy = alternative.policy();
        let input_len = u64::try_from(shared.len()).unwrap_or(u64::MAX);
        if let Some(rejected) = input_bytes_refusal(policy.limits(), input_len) {
            return Err(Box::new(rejected));
        }

        // (b) the identification, under this alternative's kind and input formats.
        let id = match walk.identify(self, shared) {
            IdentifyOutcome::Refused(rejected) => return Err(Box::new(rejected.clone())),
            IdentifyOutcome::Identified(id) => u64::from(id.code()),
        };
        if let Some(rejected) = identify_refusal(policy, id) {
            return Err(Box::new(rejected));
        }
        let row = row_for_id(id).ok_or_else(internal_rejection)?;
        let input_format = row.decoder.ok_or_else(internal_rejection)?;

        // (a) the policy alone: the output must hold the request. Reported after (b), so an unsupported input
        // is named in this reason too.
        let attempt = alternative.attempt_params()?;

        // (c) a fact an earlier attempt's decoder established: this alternative would refuse the same input.
        for fact in &walk.facts {
            if let Some(rejected) = skip_refusal(*fact, policy.kind()) {
                return Err(Box::new(rejected));
            }
        }

        // The VMs this attempt needs: a decoder for the identified format, and an encoder for the output.
        if !self.decoder_formats().contains(&input_format) {
            return Err(Box::new(Rejected::unsupported_format(row)));
        }
        if !self.encoder_formats().contains(&policy.output_format()) {
            return Err(Box::new(Rejected::output_not_available(
                policy.output_format(),
            )));
        }

        // The full attempt: fresh VMs, fresh buffers and this alternative's own limits.
        let route = Route {
            input: input_format,
            output: policy.output_format(),
            quality: policy.quality(),
        };
        let link = Arc::new(Link::new());
        let plan = Plan {
            input: shared,
            route,
            attempt: &attempt,
            limits: policy.limits(),
            link: &link,
        };
        match self.run_attempt(plan) {
            AttemptOutcome::Disarmed(done) => {
                let report = done.report;
                Ok(Disarmed {
                    bytes: done.bytes,
                    format: policy.output_format(),
                    matched: alternative.matched(),
                    background_applied: report.background_applied,
                    fitted: report.fitted,
                    metadata_dropped: report.metadata_dropped,
                    pages: done.pages,
                    color_space: done.color_space,
                    source_color_space: report.source_color_space,
                    source_color_assumed: report.source_color_assumed,
                    tone_mapping_applied: report.tone_mapping_applied,
                    gamut_mapping_applied: report.gamut_mapping_applied,
                    encoder: done.encoder,
                })
            }
            AttemptOutcome::Rejected(stopped) => {
                if let Some(fact) = stopped.fact {
                    walk.facts.push(fact);
                }
                Err(stopped.failure)
            }
        }
    }
}
