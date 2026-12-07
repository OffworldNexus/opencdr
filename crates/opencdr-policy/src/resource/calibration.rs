//! The constants of the resource model (ADR-0003 decision 1). A scalar is a `c_*` (bytes), a `k_*` (a ratio or bytes
//! per column) or a fuel weight; a rate table is fuel units per pixel for one input and output layout. Each constant
//! carries a symbol, a unit and a doc line. Their values come only from the generated `png_measured` file:
//! [`Calibration::unmeasured`] carries none, and [`Calibration::png`] is unmeasured until that file is measured.

use opencdr_ir::Layout;

use super::jpeg_measured;
use super::png_measured;

/// The number of scalar constants; the length of a [`Calibration`]'s scalars.
const SCALAR_COUNT: usize = 24;

/// The number of constants of the PNG model: the ones the ladder fits, [`Constant::PNG`].
const PNG_COUNT: usize = 19;

/// The unit of every constant: a stored constant `c` is `c / RATIO_SCALE` of the constant's unit. Ratios such as 2.59
/// bytes per band byte are integers at this scale. A quantity's constant part is rounded up once, in `evaluate`; a term
/// with no constant is exact. The fit (`scripts/budgets_fit.py`) reads this value from the measurement's first line.
///
/// The TIFF constants (`c_te`, `k_te`, `k_z`) use the same scale, so a measured TIFF value is stored as its real value
/// times `RATIO_SCALE`, like every other constant. [`crate::resource::tiff_pixel_budget`] works at that scale, so it
/// rounds nothing before its final floor.
pub const RATIO_SCALE: u64 = 1 << 16;

/// The number of pixel layouts the IR carries; a rate table is this square.
pub const LAYOUT_COUNT: usize = 8;

/// The eight IR layouts in wire-code order: `LAYOUTS[i]` has code `i + 1`.
pub const LAYOUTS: [Layout; LAYOUT_COUNT] = [
    Layout::Rgb8,
    Layout::Rgba8,
    Layout::Gray8,
    Layout::GrayAlpha8,
    Layout::Rgb16,
    Layout::Rgba16,
    Layout::Gray16,
    Layout::GrayAlpha16,
];

/// A rate table: fuel units per pixel, indexed `[input layout][output layout]` in wire-code order.
pub type Table = [[u64; LAYOUT_COUNT]; LAYOUT_COUNT];

/// The index of `layout` in a rate table: its wire code less one.
#[must_use]
pub fn table_index(layout: Layout) -> usize {
    usize::from(layout.code().saturating_sub(1))
}

/// A scalar constant of the model. Its value is stored in fixed point: the stored integer `v` is `v / RATIO_SCALE` of
/// the constant's unit (see [`Constant::unit`]), so a ratio such as 2.59 bytes per band byte is stored as 169 942.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Constant {
    /// `c_dec`.
    CDec,
    /// `k_band`.
    KBand,
    /// `k_bandin`.
    KBandIn,
    /// `k_acc`.
    KAcc,
    /// `k_in`.
    KIn,
    /// `k_adam`.
    KAdam,
    /// `c_ver`.
    CVer,
    /// `c_enc`.
    CEnc,
    /// `k_row`.
    KRow,
    /// `k_eband`.
    KEBand,
    /// `f0`.
    FZero,
    /// `f_row`.
    FRow,
    /// `f_fit`.
    FFit,
    /// `f_adam`.
    FAdam,
    /// `v0`.
    VZero,
    /// `v_f`.
    VFrame,
    /// `v_b`.
    VWindow,
    /// `e0`.
    EZero,
    /// `e_row`.
    ERow,
    /// `c_te`: TIFF encoder state (the Deflate state), in bytes.
    CTiffEncode,
    /// `k_te`: TIFF encoder bytes per output column and sample: one strip's raw rows.
    KTiffEncode,
    /// `k_z`: the compressed fraction of a page's samples: at most one plus Deflate's stored-block overhead on
    /// incompressible pixels, and zero for uncompressed strips.
    KZ,
    /// `c_je`: JPEG encoder state that does not depend on the picture's width (the writer, the tables, the stack), in
    /// bytes.
    CJpegEncode,
    /// `k_je`: JPEG encoder bytes per output column: the component rows of one MCU row (sixteen rows at 4:2:0).
    KJpegEncode,
}

impl Constant {
    /// The constants of the PNG model, in the order of the generated `SCALARS`: the ones the ladder fits.
    pub const PNG: [Self; PNG_COUNT] = [
        Self::CDec,
        Self::KBand,
        Self::KBandIn,
        Self::KAcc,
        Self::KIn,
        Self::KAdam,
        Self::CVer,
        Self::CEnc,
        Self::KRow,
        Self::KEBand,
        Self::FZero,
        Self::FRow,
        Self::FFit,
        Self::FAdam,
        Self::VZero,
        Self::VFrame,
        Self::VWindow,
        Self::EZero,
        Self::ERow,
    ];

    /// Every scalar constant, in the order of [`Calibration`]'s slots: the PNG constants, then the TIFF encoder's.
    pub const ALL: [Self; SCALAR_COUNT] = [
        Self::CDec,
        Self::KBand,
        Self::KBandIn,
        Self::KAcc,
        Self::KIn,
        Self::KAdam,
        Self::CVer,
        Self::CEnc,
        Self::KRow,
        Self::KEBand,
        Self::FZero,
        Self::FRow,
        Self::FFit,
        Self::FAdam,
        Self::VZero,
        Self::VFrame,
        Self::VWindow,
        Self::EZero,
        Self::ERow,
        Self::CTiffEncode,
        Self::KTiffEncode,
        Self::KZ,
        Self::CJpegEncode,
        Self::KJpegEncode,
    ];

    /// The symbol of this constant in the model, such as `c_dec`.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::CDec => "c_dec",
            Self::KBand => "k_band",
            Self::KBandIn => "k_bandin",
            Self::KAcc => "k_acc",
            Self::KIn => "k_in",
            Self::KAdam => "k_adam",
            Self::CVer => "c_ver",
            Self::CEnc => "c_enc",
            Self::KRow => "k_row",
            Self::KEBand => "k_eband",
            Self::FZero => "f0",
            Self::FRow => "f_row",
            Self::FFit => "f_fit",
            Self::FAdam => "f_adam",
            Self::VZero => "v0",
            Self::VFrame => "v_f",
            Self::VWindow => "v_b",
            Self::EZero => "e0",
            Self::ERow => "e_row",
            Self::CTiffEncode => "c_te",
            Self::KTiffEncode => "k_te",
            Self::KZ => "k_z",
            Self::CJpegEncode => "c_je",
            Self::KJpegEncode => "k_je",
        }
    }

    /// The unit the constant's value is counted in, before the fixed-point scale: the stored value is `value / RATIO_SCALE`
    /// of this unit.
    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::CDec | Self::CVer | Self::CEnc => "bytes",
            Self::KBand | Self::KBandIn | Self::KAdam | Self::KEBand => "ratio",
            Self::KAcc | Self::KIn | Self::KRow => "bytes per column byte",
            Self::FZero | Self::VZero | Self::VFrame | Self::EZero => "fuel units",
            Self::FRow | Self::ERow => "fuel units per row",
            Self::CTiffEncode => "bytes",
            Self::KTiffEncode => "bytes per row byte",
            Self::KZ => "ratio",
            Self::CJpegEncode => "bytes",
            Self::KJpegEncode => "bytes per column",
            Self::VWindow => "fuel units per window byte",
            Self::FFit | Self::FAdam => "fuel units per input pixel",
        }
    }

    /// What the constant measures, in one line.
    #[must_use]
    pub const fn doc(self) -> &'static str {
        match self {
            Self::CDec => "decoder state that does not depend on the picture: glue and code tables",
            Self::KBand => "decoder memory per byte of the output band",
            Self::KBandIn => "decoder memory per byte of the input band",
            Self::KAcc => "resampler accumulators per output column and byte of the output pixel",
            Self::KIn => "input row buffers per input column and byte of the input pixel",
            Self::KAdam => {
                "bytes held per input byte of an Adam7 picture (the whole frame is kept)"
            }
            Self::CVer => "the verifier module's fixed memory",
            Self::CEnc => {
                "encoder state that does not depend on the picture: the zlib stream and the writer"
            }
            Self::KRow => "encoder row buffers per output column and byte of the output pixel",
            Self::KEBand => "encoder memory per byte of the output band",
            Self::FZero => "fixed decoder work",
            Self::FRow => "decoder work per input row",
            Self::FFit => "decoder work per input pixel of a page resized to its box",
            Self::FAdam => "decoder work per input pixel of an Adam7 picture",
            Self::VZero => "fixed verifier work",
            Self::VFrame => "verifier work per IR frame",
            Self::VWindow => "verifier work per byte of the window it reads",
            Self::EZero => "fixed encoder work",
            Self::ERow => "encoder work per output row",
            Self::CTiffEncode => "TIFF encoder state (the Deflate state), in bytes",
            Self::KTiffEncode => {
                "TIFF encoder bytes per output column and sample: one strip's raw rows"
            }
            Self::KZ => {
                "the compressed fraction of a page's samples: at most one plus Deflate's stored-block overhead on incompressible pixels, and zero for uncompressed strips"
            }
            Self::CJpegEncode => "JPEG encoder state that does not depend on the width, in bytes",
            Self::KJpegEncode => {
                "JPEG encoder bytes per output column: the component rows of one MCU row, held while it is encoded"
            }
        }
    }

    /// This constant's slot in a [`Calibration`].
    const fn slot(self) -> usize {
        self as usize
    }
}

/// Which rate table a formula reads: fuel units per pixel, by input and output layout, stored in fixed point (each cell
/// is `value / RATIO_SCALE` fuel units per pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateTable {
    /// `DEC`: the decoder's work per input pixel.
    Decode,
    /// `ENC`: the encoder's work per output pixel.
    Encode,
}

impl RateTable {
    /// The table's symbol in the model.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Decode => "DEC",
            Self::Encode => "ENC",
        }
    }
}

/// The record of the measurement the shipped constants come from (the generated file's `LADDER`).
#[must_use]
pub fn measured_ladder() -> LadderInfo {
    png_measured::LADDER
}

/// The record of the measurement a calibration came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LadderInfo {
    /// The number of rows the measurement ran.
    pub rows: u32,
    /// The sizes the rows covered, in words.
    pub sizes_description: &'static str,
    /// The workload the constants are the reference for.
    pub reference: &'static str,
}

/// The measured values of the constants. Empty until a measurement supplies them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calibration {
    scalars: [Option<u64>; SCALAR_COUNT],
    decode: Option<Table>,
    encode: Option<Table>,
}

impl Calibration {
    /// A calibration with no constant measured: every formula that needs one is `Unmeasured`.
    #[must_use]
    pub const fn unmeasured() -> Self {
        Self {
            scalars: [None; SCALAR_COUNT],
            decode: None,
            encode: None,
        }
    }

    /// A calibration with every constant and every rate cell zero. A basis reads its `fixed` part from it.
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            scalars: [Some(0); SCALAR_COUNT],
            decode: Some([[0; LAYOUT_COUNT]; LAYOUT_COUNT]),
            encode: Some([[0; LAYOUT_COUNT]; LAYOUT_COUNT]),
        }
    }

    /// The shipped calibration: the generated measurement, or [`Calibration::unmeasured`] while that file has not
    /// been measured.
    #[must_use]
    pub fn png() -> Self {
        if !png_measured::MEASURED {
            return Self::unmeasured();
        }
        let mut calibration = Self {
            decode: Some(png_measured::DECODE),
            encode: Some(png_measured::ENCODE),
            ..Self::unmeasured()
        };
        for (constant, value) in png_measured::SCALARS {
            calibration = calibration.with(constant, value);
        }
        calibration
    }

    /// The shipped JPEG calibration: the constants of the JPEG encoder's measurement (RES-3), or
    /// [`Calibration::unmeasured`] while that measurement has not supplied them.
    #[must_use]
    pub fn jpeg() -> Self {
        let mut calibration = Self::unmeasured();
        if jpeg_measured::MEASURED {
            for (constant, value) in jpeg_measured::SCALARS {
                calibration = calibration.with(constant, value);
            }
        }
        calibration
    }

    /// The same calibration with `constant` set to `value`.
    #[must_use]
    pub fn with(mut self, constant: Constant, value: u64) -> Self {
        if let Some(slot) = self.scalars.get_mut(constant.slot()) {
            *slot = Some(value);
        }
        self
    }

    /// The same calibration with `table` set to `values`.
    #[must_use]
    pub fn with_table(mut self, table: RateTable, values: Table) -> Self {
        match table {
            RateTable::Decode => self.decode = Some(values),
            RateTable::Encode => self.encode = Some(values),
        }
        self
    }

    /// The measured value of `constant`, if one was supplied.
    #[must_use]
    pub fn value(&self, constant: Constant) -> Option<u64> {
        self.scalars.get(constant.slot()).copied().flatten()
    }

    /// The measured rate of `table` for one input and output layout, if the table was supplied.
    #[must_use]
    pub fn rate(&self, table: RateTable, input: Layout, output: Layout) -> Option<u64> {
        let values = match table {
            RateTable::Decode => self.decode.as_ref(),
            RateTable::Encode => self.encode.as_ref(),
        }?;
        values
            .get(table_index(input))?
            .get(table_index(output))
            .copied()
    }
}
