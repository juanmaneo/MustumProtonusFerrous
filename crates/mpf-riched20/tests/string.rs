use mpf_riched20::string::insert;

#[test]
fn inserts_at_start_middle_and_end() {
    let mut text = "ac".encode_utf16().collect::<Vec<_>>();

    assert!(insert(&mut text, 0, &[b'X' as u16]));
    assert!(insert(&mut text, 2, &[b'Y' as u16]));
    let end = text.len();
    assert!(insert(&mut text, end, &[b'Z' as u16]));

    assert_eq!(String::from_utf16(&text).unwrap(), "XaYcZ");
}

#[test]
fn inserts_arbitrary_utf16_code_units_without_normalizing_them() {
    let mut text = vec![b'a' as u16, b'b' as u16];
    let inserted = [0, 0xD800];

    assert!(insert(&mut text, 1, &inserted));

    assert_eq!(text, [b'a' as u16, 0, 0xD800, b'b' as u16]);
}

#[test]
fn empty_insert_is_a_noop_and_out_of_range_offset_fails_unchanged() {
    let mut text = "hello".encode_utf16().collect::<Vec<_>>();
    let original = text.clone();

    let end = text.len();
    assert!(insert(&mut text, end, &[]));
    assert!(!insert(&mut text, end + 1, &[b'!' as u16]));
    assert_eq!(text, original);
}
