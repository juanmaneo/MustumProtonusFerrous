//! Integration tests for `mpf_ntdll::sid`.
//!
//! Tests for `mpf_ntdll::sid`, covering behavior from Wine's `rtl.c` and safe-slice
//! deviations from `dlls/ntdll/sec.c`.

use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_SID,
    STATUS_SUCCESS,
};
use mpf_ntdll::rtlstr::UnicodeString;
use mpf_ntdll::sid::{
    rtl_allocate_and_initialize_sid, rtl_convert_sid_to_unicode_string, rtl_copy_sid,
    rtl_equal_prefix_sid, rtl_equal_sid, rtl_free_sid, rtl_identifier_authority_sid,
    rtl_initialize_sid, rtl_length_required_sid, rtl_length_sid, rtl_sub_authority_count_sid,
    rtl_sub_authority_sid, rtl_valid_sid, SidError, SID_MAX_SUB_AUTHORITIES, SID_REVISION,
};

const NT_AUTHORITY: [u8; 6] = [0, 0, 0, 0, 0, 5];

/// Builds a SID byte string: header, then little-endian sub-authorities.
fn sid(revision: u8, authority: [u8; 6], subs: &[u32]) -> Vec<u8> {
    let count = u8::try_from(subs.len()).expect("test SIDs have at most 255 sub-authorities");
    let mut bytes = vec![revision, count];
    bytes.extend_from_slice(&authority);
    for sub in subs {
        bytes.extend(sub.to_le_bytes());
    }
    bytes
}

fn valid_sid(subs: &[u32]) -> Vec<u8> {
    sid(SID_REVISION, NT_AUTHORITY, subs)
}

fn nul_terminated_utf16(text: &str) -> Vec<u16> {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    units
}

#[test]
fn ours_valid_sid_checks_only_the_header() {
    assert!(
        rtl_valid_sid(&valid_sid(&[18])),
        "a revision-1 SID with one sub-authority should be valid"
    );
    assert!(
        rtl_valid_sid(&[SID_REVISION, 0]),
        "a SID with no sub-authorities should be valid when its header is present"
    );
    assert!(
        rtl_valid_sid(&[SID_REVISION, SID_MAX_SUB_AUTHORITIES]),
        "the maximum sub-authority count should be accepted"
    );
    assert!(
        !rtl_valid_sid(&sid(2, NT_AUTHORITY, &[])),
        "a SID with an unknown revision should be invalid"
    );
    assert!(
        !rtl_valid_sid(&[SID_REVISION, SID_MAX_SUB_AUTHORITIES + 1]),
        "a sub-authority count above 15 should be invalid"
    );
    assert!(
        !rtl_valid_sid(&[SID_REVISION]),
        "a one-byte slice has no count byte and should be invalid"
    );
    assert!(!rtl_valid_sid(&[]), "an empty slice should be invalid");
}

#[test]
fn ours_length_required_matches_c_struct_arithmetic() {
    assert_eq!(
        rtl_length_required_sid(0),
        8,
        "zero sub-authorities should yield the header length, as C's wrapped arithmetic does"
    );
    assert_eq!(
        rtl_length_required_sid(1),
        12,
        "one sub-authority should add one DWORD to the struct size"
    );
    assert_eq!(
        rtl_length_required_sid(15),
        68,
        "the maximum sub-authority count should give the maximum SID length"
    );
}

#[test]
fn ours_length_sid_reads_the_count_byte() {
    assert_eq!(
        rtl_length_sid(&valid_sid(&[1, 2])),
        Ok(16),
        "a SID with two sub-authorities should be 16 bytes"
    );
    assert_eq!(
        rtl_length_sid(&[SID_REVISION]),
        Err(SidError::Truncated),
        "a SID without its count byte should report truncation"
    );
}

#[test]
fn ours_equal_sid_compares_every_byte() {
    let a = valid_sid(&[1, 2]);
    assert!(
        rtl_equal_sid(&a, &valid_sid(&[1, 2])),
        "identical SIDs should compare equal"
    );
    assert!(
        !rtl_equal_sid(&a, &valid_sid(&[1, 3])),
        "a differing last sub-authority should compare unequal"
    );
    assert!(
        !rtl_equal_sid(&a, &sid(SID_REVISION, [0, 0, 0, 0, 0, 6], &[1, 2])),
        "a differing identifier authority should compare unequal"
    );
    assert!(
        !rtl_equal_sid(&a, &valid_sid(&[1])),
        "SIDs with different sub-authority counts should compare unequal"
    );
    assert!(
        !rtl_equal_sid(&a, &[SID_REVISION, 2, 0, 0, 0, 0, 0, 5]),
        "a second SID shorter than its header count should compare unequal"
    );
    assert!(
        !rtl_equal_sid(&[9, 0], &[9, 0]),
        "invalid SIDs should never compare equal"
    );
}

#[test]
fn ours_equal_prefix_ignores_only_the_last_sub_authority() {
    let a = valid_sid(&[1, 2]);
    assert!(
        rtl_equal_prefix_sid(&a, &valid_sid(&[1, 3])),
        "SIDs that differ only in the last sub-authority should share a prefix"
    );
    assert!(
        !rtl_equal_prefix_sid(&a, &valid_sid(&[9, 2])),
        "a differing earlier sub-authority should break the prefix"
    );
    assert!(
        !rtl_equal_prefix_sid(&a, &sid(SID_REVISION, [0, 0, 0, 0, 0, 6], &[1, 2])),
        "a differing identifier authority should break the prefix"
    );
    assert!(
        !rtl_equal_prefix_sid(&a, &valid_sid(&[1])),
        "different sub-authority counts should break the prefix"
    );
    assert!(
        rtl_equal_prefix_sid(&valid_sid(&[7]), &valid_sid(&[8])),
        "a single-sub-authority SID should compare its header alone as the prefix"
    );
    let zero_count_first = sid(SID_REVISION, [1, 2, 3, 4, 5, 6], &[]);
    let zero_count_same_prefix = sid(SID_REVISION, [1, 2, 9, 8, 7, 6], &[]);
    let zero_count_different_prefix = sid(SID_REVISION, [1, 9, 3, 4, 5, 6], &[]);
    assert!(
        rtl_equal_prefix_sid(&zero_count_first, &zero_count_same_prefix),
        "Wine's wrapped zero-count length compares the first four SID bytes"
    );
    assert!(
        !rtl_equal_prefix_sid(&zero_count_first, &zero_count_different_prefix),
        "a difference in the first two identifier-authority bytes breaks the prefix"
    );
    assert!(
        !rtl_equal_prefix_sid(&a, &[SID_REVISION, 2, 0, 0, 0, 0, 0, 5]),
        "a second SID too short for the prefix should compare unequal"
    );
    assert!(
        !rtl_equal_prefix_sid(&[9, 0], &[9, 0]),
        "invalid SIDs should never share a prefix"
    );
}

#[test]
fn ours_copy_sid_writes_only_the_sid_bytes() {
    let source = valid_sid(&[4, 5]);
    let mut dest = vec![0xAA_u8; 20];
    assert_eq!(
        rtl_copy_sid(&mut dest, &source),
        Ok(()),
        "a destination larger than the SID should accept the copy"
    );
    assert_eq!(
        &dest[..16],
        source.as_slice(),
        "the first 16 destination bytes should hold the SID"
    );
    assert!(
        dest[16..].iter().all(|byte| *byte == 0xAA),
        "bytes past the SID should be left untouched"
    );
}

#[test]
fn ours_copy_sid_exact_fit_is_accepted() {
    let source = valid_sid(&[18]);
    let required_length =
        rtl_length_sid(&source).expect("a SID with a count byte should have a required length");
    let destination_length =
        usize::try_from(required_length).expect("the required SID length should fit usize");
    assert_eq!(
        destination_length,
        source.len(),
        "RtlLengthSid should report the exact size needed by RtlCopySid"
    );
    let mut dest = vec![0_u8; destination_length];
    assert_eq!(
        rtl_copy_sid(&mut dest, &source),
        Ok(()),
        "a destination of exactly the SID length should accept the copy"
    );
    assert_eq!(dest, source, "the exact-fit copy should match the source");
}

#[test]
fn ours_copy_sid_reports_short_destination() {
    let source = valid_sid(&[18]);
    let required_length =
        rtl_length_sid(&source).expect("a SID with a count byte should have a required length");
    let destination_length = usize::try_from(required_length)
        .expect("the required SID length should fit usize")
        .checked_sub(1)
        .expect("a SID's required length should be more than one byte");
    let mut dest = vec![0_u8; destination_length];
    assert_eq!(
        rtl_copy_sid(&mut dest, &source),
        Err(SidError::BufferTooSmall),
        "a destination one byte shorter than RtlLengthSid should report buffer too small"
    );
    assert!(
        dest.iter().all(|byte| *byte == 0),
        "a rejected copy should write nothing"
    );
}

#[test]
fn ours_copy_sid_reports_truncated_source() {
    let mut dest = vec![0_u8; 64];
    assert_eq!(
        rtl_copy_sid(&mut dest, &[SID_REVISION]),
        Err(SidError::Truncated),
        "a source without its count byte should report truncation"
    );
    assert_eq!(
        rtl_copy_sid(&mut dest, &[SID_REVISION, 2, 0, 0, 0, 0, 0, 5]),
        Err(SidError::Truncated),
        "a source shorter than its count should report truncation"
    );
}

#[test]
fn ours_initialize_sid_writes_header_and_zeroes_sub_authorities() {
    let mut dest = vec![0xFF_u8; 16];
    assert_eq!(
        rtl_initialize_sid(&mut dest, Some(NT_AUTHORITY), 2),
        Ok(()),
        "a two-sub-authority SID should initialize in a 16-byte buffer"
    );
    assert_eq!(
        dest,
        valid_sid(&[0, 0]),
        "initialization should write the header and zeroed sub-authorities"
    );
}

#[test]
fn ours_initialize_sid_none_authority_keeps_existing_bytes() {
    let mut dest = vec![0xFF_u8; 12];
    assert_eq!(
        rtl_initialize_sid(&mut dest, None, 1),
        Ok(()),
        "a SID with no authority should initialize"
    );
    assert_eq!(dest[0], SID_REVISION, "the revision should be written");
    assert_eq!(dest[1], 1, "the count should be written");
    assert_eq!(
        &dest[2..8],
        &[0xFF; 6],
        "an absent authority should leave the existing authority bytes untouched"
    );
    assert_eq!(&dest[8..], &[0; 4], "sub-authorities should be zeroed");
}

#[test]
fn ours_initialize_sid_rejects_count_above_maximum() {
    let mut dest = vec![0xFF_u8; 128];
    assert_eq!(
        rtl_initialize_sid(&mut dest, Some(NT_AUTHORITY), SID_MAX_SUB_AUTHORITIES + 1),
        Err(SidError::InvalidParameter),
        "a count above 15 should be rejected"
    );
    assert!(
        dest.iter().all(|byte| *byte == 0xFF),
        "a rejected initialization should write nothing"
    );
}

#[test]
fn ours_initialize_sid_reports_short_destination() {
    let mut dest = vec![0xFF_u8; 15];
    assert_eq!(
        rtl_initialize_sid(&mut dest, Some(NT_AUTHORITY), 2),
        Err(SidError::BufferTooSmall),
        "a destination shorter than the SID should report buffer too small"
    );
    assert!(
        dest.iter().all(|byte| *byte == 0xFF),
        "a rejected initialization should write nothing"
    );
}

#[test]
fn ours_sub_authority_count_reads_header_byte() {
    assert_eq!(
        rtl_sub_authority_count_sid(&valid_sid(&[1, 2, 3])),
        Ok(3),
        "the count accessor should return the header count"
    );
    assert_eq!(
        rtl_sub_authority_count_sid(&[SID_REVISION]),
        Err(SidError::Truncated),
        "a SID without a count byte should report truncation"
    );
}

#[test]
fn ours_identifier_authority_reads_six_bytes() {
    assert_eq!(
        rtl_identifier_authority_sid(&valid_sid(&[1])),
        Ok(NT_AUTHORITY),
        "the authority accessor should return the six header bytes"
    );
    assert_eq!(
        rtl_identifier_authority_sid(&[SID_REVISION, 0, 0, 0]),
        Err(SidError::Truncated),
        "a SID shorter than the header should report truncation"
    );
}

#[test]
fn ours_sub_authority_reads_little_endian_values() {
    let value = valid_sid(&[0x0102_0304, 0xAABB_CCDD]);
    assert_eq!(
        rtl_sub_authority_sid(&value, 0),
        Ok(0x0102_0304),
        "sub-authority 0 should be the first little-endian DWORD after the header"
    );
    assert_eq!(
        rtl_sub_authority_sid(&value, 1),
        Ok(0xAABB_CCDD),
        "sub-authority 1 should be the second little-endian DWORD"
    );
    assert_eq!(
        rtl_sub_authority_sid(&value, 2),
        Err(SidError::Truncated),
        "a sub-authority past the slice should report truncation"
    );
    assert_eq!(
        rtl_sub_authority_sid(&value, usize::MAX),
        Err(SidError::Truncated),
        "an index whose byte offset overflows should report truncation"
    );
    assert_eq!(
        rtl_sub_authority_sid(&value, (usize::MAX - 8) / 4),
        Err(SidError::Truncated),
        "an index whose end offset overflows should report truncation"
    );
}

#[test]
fn ours_sid_error_status_maps_each_variant() {
    let rows = [
        (SidError::Truncated, STATUS_INVALID_SID),
        (SidError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (SidError::BufferTooSmall, STATUS_BUFFER_TOO_SMALL),
    ];
    for (error, status) in rows {
        assert_eq!(
            error.status(),
            status,
            "each SID error should map to its NTSTATUS code"
        );
    }
}

#[test]
fn ours_sid_error_display_names_each_variant() {
    let rows = [
        (SidError::Truncated, "truncated SID"),
        (SidError::InvalidParameter, "invalid sub-authority count"),
        (SidError::BufferTooSmall, "buffer too small for SID"),
    ];
    for (error, display) in rows {
        assert_eq!(
            error.to_string(),
            display,
            "each SID error should have its documented display"
        );
    }
}

#[test]
fn ours_allocate_and_initialize_sid_builds_eight_sub_authorities() {
    let authority = [1, 2, 3, 4, 5, 6];
    let sub_authorities = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut sid_output = Some(vec![0xAA; 8]);

    assert_eq!(
        rtl_allocate_and_initialize_sid(Some(authority), &sub_authorities, &mut sid_output,),
        mpf_ntdll::ntstatus::STATUS_SUCCESS,
        "Wine accepts the maximum eight fixed sub-authority values"
    );
    assert_eq!(
        sid_output,
        Some(sid(SID_REVISION, authority, &sub_authorities)),
        "the output should contain the initialized header and all sub-authorities"
    );
}

#[test]
fn ours_allocate_and_initialize_sid_zeroes_missing_authority_bytes() {
    let mut sid_output = None;

    assert_eq!(
        rtl_allocate_and_initialize_sid(None, &[], &mut sid_output),
        mpf_ntdll::ntstatus::STATUS_SUCCESS,
        "Wine accepts a zero-count SID and a null authority pointer"
    );
    assert_eq!(
        sid_output,
        Some(sid(SID_REVISION, [0; 6], &[])),
        "the safe allocation should zero authority bytes absent from Wine's input"
    );
}

#[test]
fn ours_allocate_and_initialize_sid_rejects_more_than_eight_without_replacing_output() {
    let mut sid_output = Some(vec![0xAA; 8]);
    let original_sid_output = sid_output.clone();

    assert_eq!(
        rtl_allocate_and_initialize_sid(Some(NT_AUTHORITY), &[0; 9], &mut sid_output),
        STATUS_INVALID_SID,
        "Wine rejects counts above its eight fixed sub-authority arguments"
    );
    assert_eq!(
        sid_output, original_sid_output,
        "an invalid count should leave the caller's SID output unchanged"
    );
}

#[test]
fn ours_free_sid_consumes_owned_sid_and_returns_success_for_null() {
    let mut sid_output = None;
    assert_eq!(
        rtl_allocate_and_initialize_sid(Some(NT_AUTHORITY), &[1, 2], &mut sid_output),
        STATUS_SUCCESS,
        "a SID should be allocated before being freed"
    );
    assert_eq!(
        rtl_free_sid(sid_output),
        STATUS_SUCCESS,
        "freeing the owned SID should release it and return success"
    );
    assert_eq!(
        rtl_free_sid(None),
        STATUS_SUCCESS,
        "Wine's RtlFreeSid returns success for a null SID pointer"
    );
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_allocates_wine_format() {
    let sid_bytes = valid_sid(&[21, 500]);
    let mut output = UnicodeString {
        length: 0xAAAA,
        maximum_length: 0xBBBB,
        buffer: Some(vec![0xCCCC]),
    };

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut output, true),
        STATUS_SUCCESS
    );
    assert_eq!(output.length, 24, "text length excludes the NUL in bytes");
    assert_eq!(
        output.maximum_length, 26,
        "allocated capacity includes the NUL"
    );
    assert_eq!(
        output.buffer,
        Some(nul_terminated_utf16("S-1-5-21-500")),
        "allocated output should contain the decimal SID and a terminating NUL"
    );
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_writes_caller_buffer_and_preserves_tail() {
    let sid_bytes = valid_sid(&[21, 500]);
    let mut output = UnicodeString {
        length: 0,
        maximum_length: 30,
        buffer: Some(vec![0xAAAA; 15]),
    };
    let expected_text = nul_terminated_utf16("S-1-5-21-500");

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut output, false),
        STATUS_SUCCESS
    );
    assert_eq!(output.length, 24);
    assert_eq!(output.maximum_length, 30, "caller capacity is preserved");
    let output_buffer = output
        .buffer
        .as_ref()
        .expect("caller buffer remains present");
    assert_eq!(
        &output_buffer[..expected_text.len()],
        expected_text.as_slice()
    );
    assert!(
        output_buffer[expected_text.len()..]
            .iter()
            .all(|unit| *unit == 0xAAAA),
        "storage after the terminating NUL should remain untouched"
    );
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_reports_required_length_on_overflow() {
    let sid_bytes = valid_sid(&[21, 500]);
    let mut short_buffer = UnicodeString {
        length: 0,
        maximum_length: 24,
        buffer: Some(vec![0xAAAA; 12]),
    };

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut short_buffer, false),
        STATUS_BUFFER_OVERFLOW
    );
    assert_eq!(
        short_buffer.length, 24,
        "Wine writes Length before the check"
    );
    assert_eq!(short_buffer.maximum_length, 24);
    assert_eq!(short_buffer.buffer, Some(vec![0xAAAA; 12]));

    let mut size_query = UnicodeString::default();
    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut size_query, false),
        STATUS_BUFFER_OVERFLOW
    );
    assert_eq!(size_query.length, 24);
    assert_eq!(size_query.maximum_length, 0);
    assert_eq!(size_query.buffer, None);
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_rejects_short_safe_backing() {
    let sid_bytes = valid_sid(&[21, 500]);
    let mut output = UnicodeString {
        length: 0,
        maximum_length: 26,
        buffer: Some(vec![0xAAAA; 12]),
    };

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut output, false),
        STATUS_BUFFER_OVERFLOW
    );
    assert_eq!(output.length, 24);
    assert_eq!(output.maximum_length, 26);
    assert_eq!(output.buffer, Some(vec![0xAAAA; 12]));
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_preserves_wine_revision_and_authority_quirks() {
    let sid_bytes = sid(2, [0x12, 0x34, 1, 2, 3, 4], &[7]);
    let mut output = UnicodeString::default();

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&sid_bytes, &mut output, true),
        STATUS_SUCCESS
    );
    assert_eq!(
        output.buffer,
        Some(nul_terminated_utf16("S-2-16909060-7")),
        "Wine prints nonstandard revisions and only the low 32 authority bits"
    );
}

#[test]
fn ours_rtl_convert_sid_to_unicode_string_rejects_truncation_without_mutation() {
    let mut truncated_sid = valid_sid(&[21]);
    truncated_sid.truncate(8);
    let mut output = UnicodeString {
        length: 12,
        maximum_length: 24,
        buffer: Some(vec![0xAAAA; 12]),
    };
    let original_output = output.clone();

    assert_eq!(
        rtl_convert_sid_to_unicode_string(&truncated_sid, &mut output, true),
        STATUS_INVALID_SID
    );
    assert_eq!(output, original_output);
}
