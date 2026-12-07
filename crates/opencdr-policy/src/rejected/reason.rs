//! One alternative's refusal, listed under [`Code::NoAlternativeAccepted`] (IMG-10, DX-2). Its accessors are
//! the typed parts of its line in [`Rejected::render`]: the position, the name, the code, what happened, the
//! limit that explains it when there is one, and the change that fixes it.

use super::Rejected;
use crate::code::Code;
use crate::formats::Format;
use crate::limit::LimitValue;

/// One alternative's refusal, listed under [`Code::NoAlternativeAccepted`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    position: u8,
    name: String,
    code: Code,
    key: Option<&'static str>,
    limit: Option<LimitValue>,
    allowed: Vec<Format>,
    what: String,
    why: Option<String>,
    change: String,
}

impl Reason {
    /// The reason of the alternative at `position` (1-based) named `name`, from its rejection.
    #[must_use]
    pub fn new(position: u8, name: &str, rejected: &Rejected) -> Self {
        Self {
            position,
            name: name.to_owned(),
            code: rejected.code,
            key: rejected.key,
            limit: rejected.limit,
            allowed: rejected.allowed.clone(),
            what: rejected.what(),
            why: rejected.why(),
            change: rejected.change(),
        }
    }

    /// The 1-based position of the alternative.
    #[must_use]
    pub const fn position(&self) -> u8 {
        self.position
    }

    /// The effective name of the alternative.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The code of this alternative's refusal.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// The key that changes this refusal, when one does.
    #[must_use]
    pub const fn key(&self) -> Option<&'static str> {
        self.key
    }

    /// The limit of this refusal, when it has one.
    #[must_use]
    pub const fn limit(&self) -> Option<LimitValue> {
        self.limit
    }

    /// The enabled outputs that could hold the request.
    #[must_use]
    pub fn allowed(&self) -> &[Format] {
        &self.allowed
    }

    /// What happened to this alternative, in one sentence (the rejection's [`Rejected::what`]).
    #[must_use]
    pub fn what(&self) -> &str {
        &self.what
    }

    /// The limit and the page that explain this alternative's refusal (the rejection's
    /// [`Rejected::why`]), when there are some.
    #[must_use]
    pub fn why(&self) -> Option<&str> {
        self.why.as_deref()
    }

    /// The change that fixes this alternative's refusal.
    #[must_use]
    pub fn change(&self) -> &str {
        &self.change
    }
}
