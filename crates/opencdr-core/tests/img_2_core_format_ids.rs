//! IMG-2: the format ids are one dense table of 1 to 20 that round-trips. The fit cases live once, in
//! `opencdr-policy`'s `img_2_identify_and_fit` test, which runs the same arithmetic.

use opencdr_core::FormatId;

#[test]
fn img_2_format_ids_are_one_dense_table_from_one_to_twenty() {
    for (index, id) in FormatId::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(id.code()), index.saturating_add(1));
        assert_eq!(FormatId::from_u64(u64::from(id.code())), Some(id));
    }
    assert_eq!(FormatId::from_u64(0), None);
    assert_eq!(FormatId::from_u64(21), None);
    assert_eq!(FormatId::from_u64(u64::MAX), None);
}
