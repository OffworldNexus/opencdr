//! The fields of a `VerifierParams` as a test writes them. Any one may be set out of range, which is how
//! the refusal tests build their hostile words; `bytes` writes them little-endian, in the order of
//! `Params.bytes` in `proofs/OpenCDR/IR/Spec.lean`.

/// The fields of a `VerifierParams`, one per wire field, the reserved bytes 26 to 31 last.
pub struct RawParams {
    pub ir_version: u16,
    pub kind: u16,
    pub width: u32,
    pub height: u32,
    pub colour: u16,
    pub flags: u16,
    pub pixels: u64,
    pub meta: u16,
    pub reserved: [u8; 6],
}

impl RawParams {
    /// A canonical field set: IR version 1, image kind, sRGB, a 2048 box, 4,194,304 pixels, no mask.
    pub fn canonical(flags: u16) -> Self {
        Self {
            ir_version: 1,
            kind: 1,
            width: 2048,
            height: 2048,
            colour: 1,
            flags,
            pixels: 4_194_304,
            meta: 0,
            reserved: [0; 6],
        }
    }

    /// The 32 bytes these fields write, little-endian and in order.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(self.ir_version.to_le_bytes());
        bytes.extend(self.kind.to_le_bytes());
        bytes.extend(self.width.to_le_bytes());
        bytes.extend(self.height.to_le_bytes());
        bytes.extend(self.colour.to_le_bytes());
        bytes.extend(self.flags.to_le_bytes());
        bytes.extend(self.pixels.to_le_bytes());
        bytes.extend(self.meta.to_le_bytes());
        bytes.extend(self.reserved);
        bytes
    }
}
