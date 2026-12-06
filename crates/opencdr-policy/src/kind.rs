//! The policy `kind`: the shape of result an alternative accepts (design §1, ADR-0002 decision 4).
//!
//! This is a policy type. The IR's `kind u16` names the IR family and is a different thing.

spelled_enum! {
    /// The shape of result one alternative accepts. The set is closed and grows by ADR.
    pub enum Kind {
        /// Exactly one still image.
        Image = "image",
        /// One or more pages, each fitted separately, written to a multi-page output.
        Pages = "pages",
        /// One or more frames, each fitted to the box, written to an animated output.
        Animation = "animation",
    }
}

impl Kind {
    /// Every kind, in documentation order.
    pub const ALL: [Self; 3] = [Self::Image, Self::Pages, Self::Animation];
}
