//! The ordered list of alternatives (ADR-0001 decision 11, owner decision Q10): one to eight, each
//! with an effective name (its explicit name, or its 1-based position as text) unique in the list.

use crate::attempt::AttemptParams;
use crate::key;
use crate::policy::Policy;
use crate::rejected::Rejected;
use crate::usage::{UsageError, UsageReason};

/// The most alternatives one list holds (owner decision Q10).
pub const MAX_ALTERNATIVES: usize = 8;

/// The alternative that produced a `Disarmed` result: `matched {position, name}` (design §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    position: u8,
    name: String,
}

impl Matched {
    /// The 1-based position of the winning alternative.
    #[must_use]
    pub const fn position(&self) -> u8 {
        self.position
    }

    /// The effective name of the winning alternative.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// One alternative: its 1-based position, its effective name and its policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternative {
    position: u8,
    name: String,
    policy: Policy,
}

impl Alternative {
    /// The `matched` value this alternative reports when it wins.
    #[must_use]
    pub fn matched(&self) -> Matched {
        Matched {
            position: self.position,
            name: self.name.clone(),
        }
    }

    /// The 1-based position of the alternative in the list.
    #[must_use]
    pub const fn position(&self) -> u8 {
        self.position
    }

    /// The effective name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The policy of the alternative.
    #[must_use]
    pub const fn policy(&self) -> &Policy {
        &self.policy
    }

    /// The attempt's verifier parameters and options, built from this alternative's policy. See
    /// [`Policy::attempt_params`].
    ///
    /// # Errors
    ///
    /// The policy-only refusals of [`Policy::attempt_params`].
    pub fn attempt_params(&self) -> Result<AttemptParams, Box<Rejected>> {
        self.policy.attempt_params()
    }
}

/// A valid list of one to eight alternatives, in the order they are tried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternatives {
    items: Vec<Alternative>,
}

impl Alternatives {
    /// Builds a list from policies in order.
    ///
    /// # Errors
    ///
    /// `NoAlternatives` for an empty list, `TooManyAlternatives` above eight, and `DuplicateName`
    /// when two effective names are equal, naming both positions.
    pub fn new(policies: Vec<Policy>) -> Result<Self, UsageError> {
        if policies.is_empty() {
            return Err(UsageError::new(
                UsageReason::NoAlternatives,
                None,
                &["1 to 8 alternatives"],
            ));
        }
        if policies.len() > MAX_ALTERNATIVES {
            return Err(UsageError::new(
                UsageReason::TooManyAlternatives,
                None,
                &["1 to 8 alternatives"],
            ));
        }
        let mut items: Vec<Alternative> = Vec::with_capacity(policies.len());
        for (index, policy) in policies.into_iter().enumerate() {
            let position = u8::try_from(index.saturating_add(1)).unwrap_or(u8::MAX);
            let name = effective_name(&policy, position);
            if let Some(first) = items.iter().find(|item| item.name == name) {
                let detail = format!(
                    "alternatives {} and {} are both named {name}",
                    first.position, position
                );
                return Err(UsageError::new(
                    UsageReason::DuplicateName,
                    Some(key::NAME),
                    &["unique names"],
                )
                .with_detail(detail));
            }
            items.push(Alternative {
                position,
                name,
                policy,
            });
        }
        Ok(Self { items })
    }

    /// A list of one: a single policy, as the CLI and the bindings pass it.
    #[must_use]
    pub fn one(policy: Policy) -> Self {
        let name = effective_name(&policy, 1);
        Self {
            items: vec![Alternative {
                position: 1,
                name,
                policy,
            }],
        }
    }

    /// The alternatives in order.
    #[must_use]
    pub fn as_slice(&self) -> &[Alternative] {
        &self.items
    }

    /// The alternatives in order.
    pub fn iter(&self) -> core::slice::Iter<'_, Alternative> {
        self.items.iter()
    }
}

impl From<Policy> for Alternatives {
    fn from(policy: Policy) -> Self {
        Self::one(policy)
    }
}

fn effective_name(policy: &Policy, position: u8) -> String {
    policy
        .name()
        .map_or_else(|| position.to_string(), str::to_owned)
}
