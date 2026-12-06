//! A bounded reader of the TIFF structure of an EXIF block (IMG-4).
//!
//! It walks IFD0, then the Exif and GPS sub-IFDs that IFD0 points to, once each: no recursion, so
//! no loop is possible. Every offset is checked, every entry count is capped, and a value larger
//! than [`MAX_VALUE_BYTES`] is never read. Only tags the mask permits are decoded; every other
//! entry is ignored. A field that fails its rule is dropped (see [`crate::fields`]).

use opencdr_ir::{META_FIELD_COUNT, MetaEntry, MetaField, MetaFields, MetaValue};

use crate::fields;
use crate::{MetaRead, MetadataError};

/// The most entries one IFD may hold. A larger count is a malformed block.
const MAX_ENTRIES: u16 = 512;
/// The largest value read. A value over this is never read, so its field is dropped.
const MAX_VALUE_BYTES: usize = 4_096;
/// The size of one directory entry on the wire.
const ENTRY_BYTES: usize = 12;
/// The `Exif\0\0` prefix of an APP1 payload, which may precede the TIFF header.
const EXIF_PREFIX: &[u8] = b"Exif\0\0";
/// The IFD0 tag of the EXIF orientation.
const TAG_ORIENTATION: u16 = 0x0112;
/// The IFD0 tag that points to the Exif sub-IFD.
const TAG_EXIF_IFD: u16 = 0x8769;
/// The IFD0 tag that points to the GPS sub-IFD.
const TAG_GPS_IFD: u16 = 0x8825;

/// The byte order of the TIFF structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    Little,
    Big,
}

impl Order {
    fn u16(self, raw: [u8; 2]) -> u16 {
        match self {
            Self::Little => u16::from_le_bytes(raw),
            Self::Big => u16::from_be_bytes(raw),
        }
    }

    fn u32(self, raw: [u8; 4]) -> u32 {
        match self {
            Self::Little => u32::from_le_bytes(raw),
            Self::Big => u32::from_be_bytes(raw),
        }
    }
}

/// One directory entry: its tag, type, count and the four bytes of its value or offset.
#[derive(Debug, Clone, Copy)]
struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    value: [u8; 4],
}

/// Which directory an entry belongs to; a tag means different fields in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ifd {
    Image,
    Exif,
}

/// Reads the fields `mask` permits from an EXIF block: the entries in ascending field order, one per field, and how
/// many permitted fields the block carries that were not emitted (their value failed its rule).
pub(crate) fn read(block: &[u8], mask: MetaFields) -> Result<MetaRead, MetadataError> {
    let tiff = block.strip_prefix(EXIF_PREFIX).unwrap_or(block);
    let order = byte_order(tiff)?;
    let image_offset = usize::try_from(u32_at(tiff, 4, order).ok_or(MetadataError::Malformed)?)
        .map_err(|_| MetadataError::Malformed)?;
    let image = read_ifd(tiff, image_offset, order)?;
    let mut fields = Fields::new(mask);
    collect(tiff, &image, Ifd::Image, order, &mut fields);
    // A sub-IFD that cannot be read is dropped with its fields, and is not counted as dropped: nothing was read
    // from it. IFD0 is the document's own structure, so a failure there is an error.
    if let Some(exif) = pointer(tiff, &image, TAG_EXIF_IFD, order)
        .and_then(|offset| read_ifd(tiff, offset, order).ok())
    {
        collect(tiff, &exif, Ifd::Exif, order, &mut fields);
    }
    if let Some(gps) = pointer(tiff, &image, TAG_GPS_IFD, order)
        .and_then(|offset| read_ifd(tiff, offset, order).ok())
    {
        gps_fields(tiff, &gps, order, &mut fields);
    }
    Ok(fields.finish())
}

/// The bit of a field in a [`Fields::carried`] mask.
fn bit(field: MetaField) -> u16 {
    1_u16 << field.code()
}

/// The fields of one block being read: the slot of each field (by its code), the permitted fields the block carries,
/// and the mask they are read under.
struct Fields {
    mask: MetaFields,
    slots: Vec<Option<MetaEntry>>,
    /// Bit `code` is set for each permitted field the block carries in a readable directory.
    carried: u16,
}

impl Fields {
    fn new(mask: MetaFields) -> Self {
        Self {
            mask,
            slots: (0..=META_FIELD_COUNT).map(|_| None).collect(),
            carried: 0,
        }
    }

    /// Notes that the block carries `field`, when the mask permits it.
    fn carry(&mut self, field: MetaField) {
        if self.mask.contains(field) {
            self.carried |= bit(field);
        }
    }

    /// Whether `field` already has its value (the first directory that carries it wins).
    fn is_set(&self, field: MetaField) -> bool {
        self.slots
            .get(usize::from(field.code()))
            .is_some_and(Option::is_some)
    }

    /// Stores `field`'s value when the value is within its rule and the field has none yet.
    fn store(&mut self, field: MetaField, value: Option<MetaValue>) {
        let Some(slot) = self.slots.get_mut(usize::from(field.code())) else {
            return;
        };
        if slot.is_none() {
            *slot = value.and_then(|value| MetaEntry::new(field, value).ok());
        }
    }

    /// The result: the emitted entries in ascending field order, and the carried fields that were not emitted.
    fn finish(self) -> MetaRead {
        let mut emitted = 0_u16;
        let mut entries = Vec::new();
        for (code, slot) in self.slots.into_iter().enumerate() {
            if let Some(entry) = slot {
                emitted |= 1_u16 << code;
                entries.push(entry);
            }
        }
        let dropped = u8::try_from((self.carried & !emitted).count_ones()).unwrap_or(u8::MAX);
        MetaRead { entries, dropped }
    }
}

/// The EXIF `Orientation` of the image: the value of IFD0's tag `0x0112` when it is a SHORT or
/// LONG in `1..=8`. An absent, malformed or out-of-range value is `None`, which reads as the
/// standard orientation. Only IFD0 is read, within the same bounds as [`read`].
pub(crate) fn read_orientation(block: &[u8]) -> Option<u16> {
    let tiff = block.strip_prefix(EXIF_PREFIX).unwrap_or(block);
    let order = byte_order(tiff).ok()?;
    let offset = usize::try_from(u32_at(tiff, 4, order)?).ok()?;
    let entries = read_ifd(tiff, offset, order).ok()?;
    let entry = entries.iter().find(|entry| entry.tag == TAG_ORIENTATION)?;
    let value = u16::try_from(integer(tiff, entry, order)?).ok()?;
    (1..=8).contains(&value).then_some(value)
}

fn byte_order(tiff: &[u8]) -> Result<Order, MetadataError> {
    let order = match tiff.get(0..2) {
        Some(b"II") => Order::Little,
        Some(b"MM") => Order::Big,
        _ => return Err(MetadataError::Malformed),
    };
    match u16_at(tiff, 2, order) {
        Some(42) => Ok(order),
        _ => Err(MetadataError::Malformed),
    }
}

fn read_ifd(tiff: &[u8], offset: usize, order: Order) -> Result<Vec<Entry>, MetadataError> {
    let count = u16_at(tiff, offset, order).ok_or(MetadataError::Malformed)?;
    if count > MAX_ENTRIES {
        return Err(MetadataError::Malformed);
    }
    (0..count)
        .map(|index| entry_at(tiff, offset, index, order).ok_or(MetadataError::Malformed))
        .collect()
}

fn entry_at(tiff: &[u8], offset: usize, index: u16, order: Order) -> Option<Entry> {
    let start = offset
        .checked_add(2)?
        .checked_add(usize::from(index).checked_mul(ENTRY_BYTES)?)?;
    let raw: [u8; ENTRY_BYTES] = array_at(tiff, start)?;
    Some(Entry {
        tag: order.u16(array_at(&raw, 0)?),
        kind: order.u16(array_at(&raw, 2)?),
        count: order.u32(array_at(&raw, 4)?),
        value: array_at(&raw, 8)?,
    })
}

/// The offset a pointer entry names, when the entry is present and well formed.
fn pointer(tiff: &[u8], entries: &[Entry], tag: u16, order: Order) -> Option<usize> {
    let entry = entries.iter().find(|entry| entry.tag == tag)?;
    let offset = integer(tiff, entry, order)?;
    usize::try_from(offset).ok()
}

/// Decodes every entry of one directory that the mask permits into the slot of its field. The first entry
/// for a field wins, and a field that fails its rule leaves its slot empty.
fn collect(tiff: &[u8], entries: &[Entry], ifd: Ifd, order: Order, fields: &mut Fields) {
    for entry in entries {
        let Some(field) = field_for_tag(ifd, entry.tag) else {
            continue;
        };
        // A field outside the mask is ignored whole: never decoded, never emitted, never counted.
        if !fields.mask.contains(field) {
            continue;
        }
        fields.carry(field);
        if fields.is_set(field) {
            continue;
        }
        let value = decode(tiff, field, entry, order);
        fields.store(field, value);
    }
}

/// The GPS directory: position and altitude are composites of several tags, so they are read
/// together.
fn gps_fields(tiff: &[u8], entries: &[Entry], order: Order, fields: &mut Fields) {
    let find = |tag: u16| entries.iter().find(|entry| entry.tag == tag).copied();
    let carries = |tags: &[u16]| tags.iter().any(|tag| find(*tag).is_some());
    let lat_ref = find(0x0001).and_then(|entry| ascii(tiff, &entry, order));
    let latitude = find(0x0002).and_then(|entry| rationals(tiff, &entry, order, 3));
    let lon_ref = find(0x0003).and_then(|entry| ascii(tiff, &entry, order));
    let longitude = find(0x0004).and_then(|entry| rationals(tiff, &entry, order, 3));
    let altitude_ref = match find(0x0005) {
        Some(entry) => first_byte(tiff, &entry, order),
        None => Some(0),
    };
    let altitude = find(0x0006).and_then(|entry| single_rational(tiff, &entry, order));
    if carries(&[0x0001, 0x0002, 0x0003, 0x0004]) {
        fields.carry(MetaField::GpsPosition);
    }
    if fields.mask.contains(MetaField::GpsPosition) && !fields.is_set(MetaField::GpsPosition) {
        let position =
            fields::gps_position(lat_ref.as_deref(), latitude, lon_ref.as_deref(), longitude);
        fields.store(MetaField::GpsPosition, position);
    }
    if carries(&[0x0005, 0x0006]) {
        fields.carry(MetaField::GpsAltitudeMm);
    }
    if fields.mask.contains(MetaField::GpsAltitudeMm) && !fields.is_set(MetaField::GpsAltitudeMm) {
        let altitude = altitude_ref.and_then(|reference| fields::altitude(reference, altitude));
        fields.store(MetaField::GpsAltitudeMm, altitude);
    }
}

fn field_for_tag(ifd: Ifd, tag: u16) -> Option<MetaField> {
    match (ifd, tag) {
        (Ifd::Image, 0x010F) => Some(MetaField::CameraMake),
        (Ifd::Image, 0x0110) => Some(MetaField::CameraModel),
        (Ifd::Image, 0x013B) => Some(MetaField::Artist),
        (Ifd::Image, 0x8298) => Some(MetaField::Copyright),
        (Ifd::Image, 0x010E) => Some(MetaField::Description),
        (Ifd::Exif, 0xA434) => Some(MetaField::LensModel),
        (Ifd::Exif, 0x9003) => Some(MetaField::CaptureTime),
        (Ifd::Exif, 0x9011) => Some(MetaField::CaptureUtcOffset),
        (Ifd::Exif, 0x829A) => Some(MetaField::ExposureTime),
        (Ifd::Exif, 0x829D) => Some(MetaField::FNumber),
        (Ifd::Exif, 0x8827) => Some(MetaField::Iso),
        (Ifd::Exif, 0x920A) => Some(MetaField::FocalLength),
        _ => None,
    }
}

fn decode(tiff: &[u8], field: MetaField, entry: &Entry, order: Order) -> Option<MetaValue> {
    match field {
        MetaField::CameraMake
        | MetaField::CameraModel
        | MetaField::LensModel
        | MetaField::Artist
        | MetaField::Copyright
        | MetaField::Description => fields::text(field, ascii(tiff, entry, order)?),
        MetaField::CaptureTime => fields::capture_time(&ascii(tiff, entry, order)?),
        MetaField::CaptureUtcOffset => fields::utc_offset(&ascii(tiff, entry, order)?),
        MetaField::ExposureTime | MetaField::FNumber | MetaField::FocalLength => {
            let (numerator, denominator) = single_rational(tiff, entry, order)?;
            fields::rational(numerator, denominator)
        }
        MetaField::Iso => fields::iso(integer(tiff, entry, order)?),
        MetaField::GpsPosition | MetaField::GpsAltitudeMm => None,
    }
}

/// The text of an ASCII entry, up to its first NUL. `None` for another type or a value over the
/// read cap.
fn ascii(tiff: &[u8], entry: &Entry, order: Order) -> Option<Vec<u8>> {
    if entry.kind != 2 {
        return None;
    }
    let bytes = value_bytes(tiff, entry, order)?;
    Some(
        bytes
            .split(|byte| *byte == 0)
            .next()
            .unwrap_or(&[])
            .to_vec(),
    )
}

/// The first unsigned integer of a SHORT or LONG entry.
fn integer(tiff: &[u8], entry: &Entry, order: Order) -> Option<u32> {
    let bytes = value_bytes(tiff, entry, order)?;
    match entry.kind {
        3 => u16_at(&bytes, 0, order).map(u32::from),
        4 => u32_at(&bytes, 0, order),
        _ => None,
    }
}

fn first_byte(tiff: &[u8], entry: &Entry, order: Order) -> Option<u8> {
    if entry.kind != 1 {
        return None;
    }
    value_bytes(tiff, entry, order)?.first().copied()
}

fn rationals(tiff: &[u8], entry: &Entry, order: Order, expected: u32) -> Option<Vec<(u32, u32)>> {
    if entry.kind != 5 || entry.count != expected {
        return None;
    }
    let bytes = value_bytes(tiff, entry, order)?;
    (0..usize::try_from(expected).ok()?)
        .map(|index| rational_at(&bytes, index.checked_mul(8)?, order))
        .collect()
}

fn single_rational(tiff: &[u8], entry: &Entry, order: Order) -> Option<(u32, u32)> {
    rationals(tiff, entry, order, 1)?.first().copied()
}

fn rational_at(bytes: &[u8], at: usize, order: Order) -> Option<(u32, u32)> {
    Some((
        u32_at(bytes, at, order)?,
        u32_at(bytes, at.checked_add(4)?, order)?,
    ))
}

/// The bytes of an entry's value: inline when they fit four bytes, else at the offset it names.
/// `None` when the value is over the read cap or lies outside the block.
fn value_bytes(tiff: &[u8], entry: &Entry, order: Order) -> Option<Vec<u8>> {
    let size: usize = match entry.kind {
        1 | 2 | 7 => 1,
        3 => 2,
        4 => 4,
        5 => 8,
        _ => return None,
    };
    let total = size.checked_mul(usize::try_from(entry.count).ok()?)?;
    if total > MAX_VALUE_BYTES {
        return None;
    }
    if total <= entry.value.len() {
        return entry.value.get(..total).map(<[u8]>::to_vec);
    }
    let offset = usize::try_from(order.u32(entry.value)).ok()?;
    let end = offset.checked_add(total)?;
    tiff.get(offset..end).map(<[u8]>::to_vec)
}

fn array_at<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    let end = at.checked_add(N)?;
    bytes.get(at..end)?.try_into().ok()
}

fn u16_at(bytes: &[u8], at: usize, order: Order) -> Option<u16> {
    Some(order.u16(array_at(bytes, at)?))
}

fn u32_at(bytes: &[u8], at: usize, order: Order) -> Option<u32> {
    Some(order.u32(array_at(bytes, at)?))
}
