//! The verifier's `flags` word and the metadata mode it carries (ADR-0002 decision 8, design §4.2).
//! Bit 0 animation permitted, bits 1 and 2 the metadata mode, bit 3 pages permitted, bit 4 alpha
//! optional, bits 5 to 7 reserved (zero), bits 8 to 15 the layout code.
//!
//! [`VerifierFlags::new`] and [`VerifierFlags::from_u16`] are wire and fixture builders (golden
//! vectors, hostile guests, the verifier differential). The host core never builds flags from a
//! policy: it takes the parameters of an attempt that `opencdr-policy` derives from a valid policy,
//! so the bits a kind permits are only ever set from that kind.

use crate::error::IrError;
use crate::layout::Layout;
use crate::meta_fields::MetaFields;

/// Flags bit 0: animated input is permitted.
const FLAG_ANIMATION: u16 = 0b0000_0001;
/// Flags bits 1 and 2: the metadata mode.
const FLAG_METADATA: u16 = 0b0000_0110;
/// Flags bit 3: multi-page input is permitted.
const FLAG_PAGES: u16 = 0b0000_1000;
/// Flags bit 4: the layout's alpha twin is accepted too.
const FLAG_ALPHA_OPTIONAL: u16 = 0b0001_0000;
/// Flags bits 5 to 7: reserved, zero.
const FLAG_RESERVED: u16 = 0b1110_0000;

/// The metadata mode of the verifier's flags (bits 1 and 2). Value `3` is not a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaMode {
    /// Pixels only (code 0).
    None,
    /// The allow-listed fields are written into the output (code 1).
    Keep,
    /// The allow-listed fields are returned typed beside the file (code 2).
    External,
}

impl MetaMode {
    /// The two-bit wire code.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Keep => 1,
            Self::External => 2,
        }
    }

    /// Reads a two-bit wire code. Code `3` is `UnknownMetaMode`.
    ///
    /// # Errors
    ///
    /// `UnknownMetaMode` for any code outside `0..=2`.
    pub const fn from_code(code: u16) -> Result<Self, IrError> {
        Ok(match code {
            0 => Self::None,
            1 => Self::Keep,
            2 => Self::External,
            _ => return Err(IrError::UnknownMetaMode),
        })
    }
}

/// The verifier's `flags` word (`u16`): what one attempt permits and the layout it admits. Built only
/// by [`VerifierFlags::new`] or [`VerifierFlags::from_u16`], so the alpha-twin rule always holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifierFlags {
    animation: bool,
    metadata: MetaMode,
    pages: bool,
    alpha_optional: bool,
    layout: Layout,
}

impl VerifierFlags {
    /// The flags of one attempt. `alpha_optional` admits the alpha twin of `layout`, which exists
    /// only for RGB8 (code 1) and RGB16 (code 5).
    ///
    /// # Errors
    ///
    /// `AlphaTwinLayout` when `alpha_optional` is set on any other layout.
    pub fn new(
        animation: bool,
        metadata: MetaMode,
        pages: bool,
        alpha_optional: bool,
        layout: Layout,
    ) -> Result<Self, IrError> {
        if alpha_optional && !matches!(layout, Layout::Rgb8 | Layout::Rgb16) {
            return Err(IrError::AlphaTwinLayout);
        }
        Ok(Self {
            animation,
            metadata,
            pages,
            alpha_optional,
            layout,
        })
    }

    /// Reads a flags word, refusing every non-canonical one.
    ///
    /// # Errors
    ///
    /// `UnknownFlags` for any of bits 5 to 7, `UnknownMetaMode` for metadata `3`, `UnknownLayout`
    /// for a layout code outside `1..=8`, and `AlphaTwinLayout` for bit 4 on a non-RGB layout.
    pub fn from_u16(bits: u16) -> Result<Self, IrError> {
        if bits & FLAG_RESERVED != 0 {
            return Err(IrError::UnknownFlags);
        }
        let metadata = MetaMode::from_code((bits & FLAG_METADATA) >> 1)?;
        let layout = Layout::from_code(bits >> 8)?;
        Self::new(
            bits & FLAG_ANIMATION != 0,
            metadata,
            bits & FLAG_PAGES != 0,
            bits & FLAG_ALPHA_OPTIONAL != 0,
            layout,
        )
    }

    /// The flags word.
    #[must_use]
    pub fn to_u16(self) -> u16 {
        u16::from(self.animation)
            | (self.metadata.code() << 1)
            | (u16::from(self.pages) << 3)
            | (u16::from(self.alpha_optional) << 4)
            | (self.layout.code() << 8)
    }

    /// Whether animated input is permitted (bit 0).
    #[must_use]
    pub const fn animation(self) -> bool {
        self.animation
    }

    /// The metadata mode (bits 1 and 2).
    #[must_use]
    pub const fn metadata(self) -> MetaMode {
        self.metadata
    }

    /// Whether multi-page input is permitted (bit 3).
    #[must_use]
    pub const fn pages(self) -> bool {
        self.pages
    }

    /// Whether the layout's alpha twin is accepted too (bit 4).
    #[must_use]
    pub const fn alpha_optional(self) -> bool {
        self.alpha_optional
    }

    /// The layout (bits 8 to 15).
    #[must_use]
    pub const fn layout(self) -> Layout {
        self.layout
    }

    /// The mode/mask rule: the metadata field mask is empty exactly when the mode is `none`. Every
    /// constructor that takes both (`VerifierParams`, `DecoderOptions`) calls this one check.
    #[must_use]
    pub fn metadata_mask_ok(self, mask: MetaFields) -> bool {
        (self.metadata == MetaMode::None) == mask.is_empty()
    }
}
