//! `StringFromGUID2` from Wine's `dlls/combase/combase.c`, through the public API.

use mpf_combase::{string_from_guid2, Guid, CHARS_IN_GUID};

fn wide(text: &str) -> Vec<u16> {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    units
}

fn sample() -> Guid {
    Guid {
        data1: 0x1234_5678,
        data2: 0x9abc,
        data3: 0xdef0,
        data4: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
    }
}

/// The braced, upper-case form is 38 characters plus the terminator, which is 39 units.
#[test]
fn formats_braced_uppercase_with_terminator() {
    let out = string_from_guid2(Some(&sample()), 39).unwrap();
    assert_eq!(out, wide("{12345678-9ABC-DEF0-0123-456789ABCDEF}"));
    assert_eq!(out.len(), CHARS_IN_GUID);
}

/// Every field is zero-padded to its width, so small values keep their leading zeros.
#[test]
fn pads_small_fields_with_zeros() {
    let guid = Guid {
        data1: 1,
        data2: 2,
        data3: 3,
        data4: [0, 0, 0, 0, 0, 0, 0, 0xf],
    };
    let out = string_from_guid2(Some(&guid), 39).unwrap();
    assert_eq!(out, wide("{00000001-0002-0003-0000-00000000000F}"));
}

/// A null GUID pointer gives 0 in Wine, which is `None` here.
#[test]
fn null_guid_is_none() {
    assert_eq!(string_from_guid2(None, 39), None);
}

/// A buffer shorter than 39 units is refused, as Wine's `cmax` check does.
#[test]
fn buffer_one_unit_short_is_none() {
    assert_eq!(string_from_guid2(Some(&sample()), 38), None);
}

/// A negative `cmax` is refused and must not wrap into a large size.
#[test]
fn negative_cmax_is_none() {
    assert_eq!(string_from_guid2(Some(&sample()), -1), None);
    assert_eq!(string_from_guid2(Some(&sample()), i32::MIN), None);
}

/// A buffer larger than needed still gets exactly the 39 units of the GUID.
#[test]
fn larger_buffer_gets_exact_length() {
    let out = string_from_guid2(Some(&sample()), 100).unwrap();
    assert_eq!(out.len(), CHARS_IN_GUID);
}
