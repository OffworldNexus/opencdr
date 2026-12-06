//! CRC-32 as PNG defines it (ISO 3309 polynomial, reflected, initial and final `0xFFFFFFFF`), table driven, and
//! streamed: a chunk's CRC covers its type and body, which the chunk writer passes in pieces so no copy is made.
//! The table is a constant built at compile time; there is no static state.

/// The reflected polynomial `0xEDB88320`.
const POLYNOMIAL: u32 = 0xEDB8_8320;

/// The 256-entry table, built by a `const` loop over the index.
#[allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a const table build: the index is the loop counter, bounded to 256 by the loop, and the arithmetic is \
              the CRC step on constant values that cannot overflow"
)]
const TABLE: [u32; 256] = {
    let mut table = [0_u32; 256];
    let mut n = 0_u32;
    while n < 256 {
        let mut c = n;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 {
                POLYNOMIAL ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        table[n as usize] = c;
        n += 1;
    }
    table
};

/// A running CRC-32. [`Crc32::update`] may be called with any split of the covered bytes.
#[derive(Debug, Clone, Copy)]
pub struct Crc32(u32);

impl Crc32 {
    /// The CRC of no bytes yet.
    #[must_use]
    pub const fn new() -> Self {
        Self(u32::MAX)
    }

    /// Covers `bytes` next.
    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.0;
        for &byte in bytes {
            let index = usize::try_from((crc ^ u32::from(byte)) & 0xFF).unwrap_or(0);
            let entry = TABLE.get(index).copied().unwrap_or(0);
            crc = entry ^ (crc >> 8);
        }
        self.0 = crc;
    }

    /// The CRC of everything covered.
    #[must_use]
    pub const fn finish(self) -> u32 {
        !self.0
    }
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}
