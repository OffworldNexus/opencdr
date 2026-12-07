//! The provisional constants of the resource model (ADR-0003 decision 1). Each is filled by the
//! measurement test (#33), never typed in here: [`Calibration::unmeasured`] carries none, and a
//! formula that needs one reports `Unmeasured` instead of inventing a number.

/// The number of constants; the length of a [`Calibration`].
const CONSTANT_COUNT: usize = 20;

/// A provisional constant: `c_*` bytes, `k_*` bytes per unit, or a fuel weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constant {
    /// `c_g`: decoder glue, in bytes.
    CGlue,
    /// `k_acc`: resampler accumulator bytes per output column and channel.
    KAcc,
    /// `c_png`: PNG decoder state, in bytes.
    CPng,
    /// `c_pe`: PNG encoder state, in bytes.
    CPngEncode,
    /// `k_cv`: channel, depth and alpha conversion bytes per output sample.
    KChannel,
    /// `c_cms`: colour conversion state, in bytes.
    CColour,
    /// `k_cms`: colour conversion bytes per input column.
    KColour,
    /// `f0`: fixed decode fuel.
    F0,
    /// `f_b`: decode fuel per input byte.
    FInputByte,
    /// `f_in`: decode fuel per input pixel.
    FInPixel,
    /// `f_out`: decode fuel per output pixel.
    FOutPixel,
    /// `f_cv`: conversion fuel per output pixel.
    FConvert,
    /// `v0`: fixed verify fuel.
    V0,
    /// `v_f`: verify fuel per frame.
    VFrame,
    /// `v_b`: verify fuel per control byte.
    VControlByte,
    /// `e0`: fixed encode fuel.
    E0,
    /// `e_px`: encode fuel per output pixel.
    EPixel,
    /// `c_te`: TIFF encoder state (the Deflate state), in bytes.
    CTiffEncode,
    /// `k_te`: TIFF encoder bytes per output column and sample: one strip's raw rows.
    KTiffEncode,
    /// `k_z`: the compressed fraction of a page's samples: at most one plus Deflate's stored-block overhead on
    /// incompressible pixels, and zero for uncompressed strips.
    KZ,
}

impl Constant {
    /// Every constant, in documentation order.
    pub const ALL: [Self; CONSTANT_COUNT] = [
        Self::CGlue,
        Self::KAcc,
        Self::CPng,
        Self::CPngEncode,
        Self::KChannel,
        Self::CColour,
        Self::KColour,
        Self::F0,
        Self::FInputByte,
        Self::FInPixel,
        Self::FOutPixel,
        Self::FConvert,
        Self::V0,
        Self::VFrame,
        Self::VControlByte,
        Self::E0,
        Self::EPixel,
        Self::CTiffEncode,
        Self::KTiffEncode,
        Self::KZ,
    ];

    /// The symbol of this constant in the model, such as `c_png`.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::CGlue => "c_g",
            Self::KAcc => "k_acc",
            Self::CPng => "c_png",
            Self::CPngEncode => "c_pe",
            Self::KChannel => "k_cv",
            Self::CColour => "c_cms",
            Self::KColour => "k_cms",
            Self::F0 => "f0",
            Self::FInputByte => "f_b",
            Self::FInPixel => "f_in",
            Self::FOutPixel => "f_out",
            Self::FConvert => "f_cv",
            Self::V0 => "v0",
            Self::VFrame => "v_f",
            Self::VControlByte => "v_b",
            Self::E0 => "e0",
            Self::EPixel => "e_px",
            Self::CTiffEncode => "c_te",
            Self::KTiffEncode => "k_te",
            Self::KZ => "k_z",
        }
    }

    /// This constant's place in a [`Calibration`].
    const fn slot(self) -> usize {
        match self {
            Self::CGlue => 0,
            Self::KAcc => 1,
            Self::CPng => 2,
            Self::CPngEncode => 3,
            Self::KChannel => 4,
            Self::CColour => 5,
            Self::KColour => 6,
            Self::F0 => 7,
            Self::FInputByte => 8,
            Self::FInPixel => 9,
            Self::FOutPixel => 10,
            Self::FConvert => 11,
            Self::V0 => 12,
            Self::VFrame => 13,
            Self::VControlByte => 14,
            Self::E0 => 15,
            Self::EPixel => 16,
            Self::CTiffEncode => 17,
            Self::KTiffEncode => 18,
            Self::KZ => 19,
        }
    }
}

/// The measured values of the constants. Empty until a measurement supplies them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calibration {
    values: [Option<u64>; CONSTANT_COUNT],
}

impl Calibration {
    /// A calibration with no constant measured: every formula that needs one is `Unmeasured`.
    #[must_use]
    pub const fn unmeasured() -> Self {
        Self {
            values: [None; CONSTANT_COUNT],
        }
    }

    /// The same calibration with `constant` set to `value`.
    #[must_use]
    pub fn with(mut self, constant: Constant, value: u64) -> Self {
        if let Some(slot) = self.values.get_mut(constant.slot()) {
            *slot = Some(value);
        }
        self
    }

    /// The measured value of `constant`, if one was supplied.
    #[must_use]
    pub fn value(&self, constant: Constant) -> Option<u64> {
        self.values.get(constant.slot()).copied().flatten()
    }
}
