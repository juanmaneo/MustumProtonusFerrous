//! Tests for the DXBC signature selection in `dxbc.rs`, derived from the rules of Wine's
//! `dlls/d3dcompiler_43/blob.c` (`check_blob_part`, `d3dcompiler_get_blob_part`) and the
//! expectations in `dlls/d3dcompiler_43/tests/blob.c`.

use super::*;

/// Builds a DXBC container with the given chunks, laid out as Wine's fixtures are.
fn dxbc(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let table_end = 32 + chunks.len() * 4;
    let total: usize = table_end + chunks.iter().map(|(_, p)| 8 + p.len()).sum::<usize>();
    let mut bytes = vec![0; table_end];
    bytes[..4].copy_from_slice(b"DXBC");
    bytes[24..28].copy_from_slice(&(total as u32).to_le_bytes());
    bytes[28..32].copy_from_slice(&(chunks.len() as u32).to_le_bytes());
    let mut offset = table_end;
    for (index, (tag, payload)) in chunks.iter().enumerate() {
        let slot = 32 + index * 4;
        bytes[slot..slot + 4].copy_from_slice(&(offset as u32).to_le_bytes());
        bytes.extend_from_slice(*tag);
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(payload);
        offset += 8 + payload.len();
    }
    bytes
}

fn tags(sections: &SignatureSections) -> Vec<[u8; 4]> {
    sections.sections.iter().map(|s| s.tag).collect()
}

#[test]
fn input_selects_the_isgn_chunk_with_its_payload() {
    let bytecode = dxbc(&[(b"ISGN", &[1, 2, 3]), (b"SHDR", &[9]), (b"OSGN", &[4])]);
    let got = get_signature_sections(&bytecode, SignaturePart::Input, 0).expect("ISGN");
    assert_eq!(
        got.sections,
        [DxbcSection {
            tag: *b"ISGN",
            data: vec![1, 2, 3]
        }],
        "input part must hold only the ISGN payload"
    );
}

#[test]
fn output_selects_the_osgn_chunk() {
    let bytecode = dxbc(&[(b"ISGN", &[1]), (b"OSGN", &[4, 5])]);
    let got = get_signature_sections(&bytecode, SignaturePart::Output, 0).expect("OSGN");
    assert_eq!(tags(&got), [*b"OSGN"], "output part must select OSGN");
    assert_eq!(got.sections[0].data, [4, 5], "output payload must be kept");
}

#[test]
fn output_accepts_osg5() {
    let bytecode = dxbc(&[(b"ISGN", &[1]), (b"OSG5", &[2])]);
    let got = get_signature_sections(&bytecode, SignaturePart::Output, 0).expect("OSG5");
    assert_eq!(tags(&got), [*b"OSG5"], "output part must accept OSG5");
}

#[test]
fn input_and_output_selects_both_in_container_order() {
    let bytecode = dxbc(&[(b"OSGN", &[2]), (b"SHDR", &[9]), (b"ISGN", &[1])]);
    let got = get_signature_sections(&bytecode, SignaturePart::InputAndOutput, 0).expect("both");
    assert_eq!(
        tags(&got),
        [*b"OSGN", *b"ISGN"],
        "combined part must keep container order"
    );
}

#[test]
fn input_and_output_accepts_osg5() {
    let bytecode = dxbc(&[(b"ISGN", &[1]), (b"OSG5", &[2])]);
    let got = get_signature_sections(&bytecode, SignaturePart::InputAndOutput, 0).expect("OSG5");
    assert_eq!(
        tags(&got),
        [*b"ISGN", *b"OSG5"],
        "combined part must accept OSG5"
    );
}

#[test]
fn combined_part_needs_exactly_two_signatures() {
    let only_input = dxbc(&[(b"ISGN", &[1])]);
    assert_eq!(
        get_signature_sections(&only_input, SignaturePart::InputAndOutput, 0),
        Err(BlobPartError::NoMatchingParts),
        "combined part with one signature must fail"
    );

    let three = dxbc(&[(b"ISGN", &[1]), (b"OSGN", &[2]), (b"OSG5", &[3])]);
    assert_eq!(
        get_signature_sections(&three, SignaturePart::InputAndOutput, 0),
        Err(BlobPartError::NoMatchingParts),
        "combined part with three signatures must fail"
    );
}

#[test]
fn duplicate_or_absent_signatures_fail() {
    let duplicate_input = dxbc(&[(b"ISGN", &[1]), (b"ISGN", &[2])]);
    assert_eq!(
        get_signature_sections(&duplicate_input, SignaturePart::Input, 0),
        Err(BlobPartError::NoMatchingParts),
        "two ISGN chunks must fail the exact-count rule"
    );

    let absent = dxbc(&[(b"SHDR", &[7])]);
    assert_eq!(
        get_signature_sections(&absent, SignaturePart::Output, 0),
        Err(BlobPartError::NoMatchingParts),
        "a container without OSGN/OSG5 must fail"
    );
}

#[test]
fn short_buffer_and_nonzero_flags_are_invalid_calls() {
    assert_eq!(
        get_signature_sections(&[0; 31], SignaturePart::Input, 0),
        Err(BlobPartError::InvalidCall),
        "data shorter than the header must be an invalid call"
    );
    let bytecode = dxbc(&[(b"ISGN", &[1])]);
    assert_eq!(
        get_signature_sections(&bytecode, SignaturePart::Input, 1),
        Err(BlobPartError::InvalidCall),
        "non-zero flags must be an invalid call"
    );
}

#[test]
fn bad_magic_is_invalid_dxbc() {
    let mut bytecode = dxbc(&[(b"ISGN", &[1])]);
    bytecode[0] = b'X';
    assert_eq!(
        get_signature_sections(&bytecode, SignaturePart::Input, 0),
        Err(BlobPartError::InvalidDxbc),
        "a non-DXBC magic must be rejected"
    );
}

#[test]
fn chunk_past_the_container_end_is_invalid_dxbc() {
    let mut bytecode = dxbc(&[(b"ISGN", &[1])]);
    // The first chunk's size field sits right after its tag, at offset 36 + 4.
    bytecode[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        get_signature_sections(&bytecode, SignaturePart::Input, 0),
        Err(BlobPartError::InvalidDxbc),
        "a chunk size beyond the container must be rejected"
    );
}

#[test]
fn hresults_match_wine() {
    assert_eq!(BlobPartError::InvalidCall.hresult(), 0x8876_086c);
    assert_eq!(BlobPartError::InvalidDxbc.hresult(), 0x8000_4005);
    assert_eq!(BlobPartError::NoMatchingParts.hresult(), 0x8000_4005);
}
