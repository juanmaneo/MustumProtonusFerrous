//! Integration tests for `ds_make_spn_a`, derived from Wine's `test_DsMakeSpn`
//! (`dlls/ntdsapi/tests/ntdsapi.c`), restricted to ASCII inputs.

use mpf_ntdsapi::{ds_make_spn_a, DsError};

const SENTINEL: u8 = 0xAA;

type SpnAVector = (
    &'static str,
    &'static str,
    Option<&'static str>,
    u16,
    Option<&'static str>,
    &'static str,
    usize,
);

/// Wine's `DsMakeSpnA` vectors: (class, name, instance, port, referrer, expected SPN, expected length incl. NUL).
const WINE_VECTORS: &[SpnAVector] = &[
    ("class", "host", None, 0, None, "class/host", 11),
    (
        "class",
        "host",
        Some("instance"),
        0,
        None,
        "class/instance/host",
        20,
    ),
    (
        "class",
        "host",
        Some("instance"),
        555,
        None,
        "class/instance:555/host",
        24,
    ),
    (
        "class",
        "host",
        Some("instance"),
        555,
        Some("referrer"),
        "class/instance:555/host",
        24,
    ),
    (
        "class",
        "host",
        None,
        555,
        Some("referrer"),
        "class/host:555",
        15,
    ),
    (
        "class",
        "127.0.0.1",
        None,
        555,
        Some("referrer"),
        "class/127.0.0.1:555/referrer",
        29,
    ),
    (
        "class",
        "127.0.0.1:22",
        None,
        555,
        Some("referrer"),
        "class/127.0.0.1:22:555/referrer",
        32,
    ),
    (
        "class",
        "127.0.0.1garbage",
        None,
        555,
        Some("referrer"),
        "class/127.0.0.1garbage:555",
        27,
    ),
    (
        "class",
        "21DA:00D3:0000:2F3B:02AA:00FF:FE28:9C5A%2",
        None,
        555,
        Some("referrer"),
        "class/21DA:00D3:0000:2F3B:02AA:00FF:FE28:9C5A%2:555/referrer",
        61,
    ),
];

#[test]
fn wine_vectors_produce_expected_spn_and_length() {
    for &(class, name, inst, port, reference, want, want_len) in WINE_VECTORS {
        let mut buf = vec![SENTINEL; want_len + 8];
        let len = ds_make_spn_a(
            Some(class.as_bytes()),
            Some(name.as_bytes()),
            inst.map(str::as_bytes),
            port,
            reference.map(str::as_bytes),
            &mut buf,
        )
        .unwrap_or_else(|e| panic!("{name}: unexpected {e:?}"));

        assert_eq!(len, want_len, "length for {want}");
        assert_eq!(&buf[..want.len()], want.as_bytes());
        assert_eq!(buf[want.len()], 0);
        assert!(buf[len..].iter().all(|&b| b == SENTINEL));
    }
}

#[test]
fn small_buffer_reports_required_length_and_is_untouched() {
    let mut buf = [SENTINEL; 10];
    let err = ds_make_spn_a(
        Some(b"class"),
        Some(b"host"),
        Some(b"instance"),
        0,
        None,
        &mut buf,
    )
    .unwrap_err();

    assert_eq!(err, DsError::BufferOverflow { required: 20 });
    assert_eq!(err.code(), 111);
    assert!(buf.iter().all(|&b| b == SENTINEL));
}

#[test]
fn null_class_or_name_is_invalid_parameter() {
    let mut buf = [SENTINEL; 16];
    let err = ds_make_spn_a(None, Some(b"host"), None, 0, None, &mut buf).unwrap_err();
    assert_eq!(err, DsError::InvalidParameter);
    assert_eq!(err.code(), 87);

    let err = ds_make_spn_a(Some(b"class"), None, None, 0, None, &mut buf).unwrap_err();
    assert_eq!(err, DsError::InvalidParameter);
    assert!(buf.iter().all(|&b| b == SENTINEL));
}

#[test]
fn non_ascii_input_is_rejected_without_writing() {
    let mut buf = [SENTINEL; 32];
    let err = ds_make_spn_a(
        Some("cläss".as_bytes()),
        Some(b"host"),
        None,
        0,
        None,
        &mut buf,
    )
    .unwrap_err();
    assert_eq!(err, DsError::InvalidParameter);
    assert!(buf.iter().all(|&b| b == SENTINEL));
}
