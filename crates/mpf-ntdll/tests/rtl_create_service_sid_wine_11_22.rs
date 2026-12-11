//! Wine 11.22 vectors for `RtlCreateServiceSid` and bounded-output behavior.

use mpf_ntdll::ntstatus::{STATUS_BUFFER_TOO_SMALL, STATUS_SUCCESS};
use mpf_ntdll::sid::rtl_create_service_sid;

const SERVICE_SID: [u8; 32] = [
    1, 6, 0, 0, 0, 0, 0, 5, 0x50, 0, 0, 0, 0x52, 0x11, 0xfc, 0xe7, 0x63, 0xac, 0x52, 0x27, 0x81,
    0x13, 0x55, 0xf5, 0xfb, 0x8d, 0x8a, 0x72, 0x52, 0xc2, 0x55, 0x5d,
];

#[test]
fn rtl_create_service_sid_matches_wine_vector_and_upcases_ascii_names() {
    for name in ["TestService", "testservice"] {
        let service_name: Vec<u16> = name.encode_utf16().collect();
        let mut output = [0xAA; 34];
        let mut length = 32;

        assert_eq!(
            rtl_create_service_sid(&service_name, &mut output[..32], &mut length),
            STATUS_SUCCESS,
            "a fitting service SID buffer should succeed for {name}"
        );
        assert_eq!(length, 32, "the reported SID length should be exact");
        assert_eq!(
            &output[..32],
            SERVICE_SID,
            "Wine's TestService vector should match regardless of ASCII case"
        );
        assert_eq!(
            &output[32..],
            &[0xAA, 0xAA],
            "bytes beyond the SID must remain untouched"
        );
    }
}

#[test]
fn rtl_create_service_sid_hashes_names_spanning_multiple_sha1_blocks() {
    let service_name = vec![u16::from(b'A'); 32];
    let mut output = [0; 32];
    let mut length = 32;

    assert_eq!(
        rtl_create_service_sid(&service_name, &mut output, &mut length),
        STATUS_SUCCESS
    );
    assert_eq!(
        output,
        [
            1, 6, 0, 0, 0, 0, 0, 5, 0x50, 0, 0, 0, 0x48, 0xf0, 0x47, 0x24, 0x16, 0x48, 0xb1, 0x1a,
            0x86, 0x40, 0xda, 0x96, 0x79, 0xe8, 0x04, 0, 0xe3, 0xc8, 0x37, 0x7b,
        ],
        "the SHA-1 padding path must handle input that fills one complete block"
    );
    assert_eq!(length, 32);
}

#[test]
fn rtl_create_service_sid_reports_required_length_without_partial_output() {
    let service_name: Vec<u16> = "TestService".encode_utf16().collect();
    let mut output = [0xAA; 32];
    let mut length = 31;

    assert_eq!(
        rtl_create_service_sid(&service_name, &mut output, &mut length),
        STATUS_BUFFER_TOO_SMALL
    );
    assert_eq!(length, 32, "a size query should return the required length");
    assert_eq!(
        output, [0xAA; 32],
        "the destination must not be partly written when capacity is short"
    );
}

#[test]
fn rtl_create_service_sid_checks_actual_slice_capacity() {
    let service_name: Vec<u16> = "TestService".encode_utf16().collect();
    let mut output = [0xAA; 31];
    let mut length = 32;

    assert_eq!(
        rtl_create_service_sid(&service_name, &mut output, &mut length),
        STATUS_BUFFER_TOO_SMALL,
        "a declared capacity cannot authorize writes outside the supplied slice"
    );
    assert_eq!(length, 32, "the required length should remain available");
    assert_eq!(
        output, [0xAA; 31],
        "a rejected buffer must remain unchanged"
    );
}
