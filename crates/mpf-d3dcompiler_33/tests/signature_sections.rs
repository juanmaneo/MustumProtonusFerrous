use mpf_d3dcompiler_33::{get_signature_sections, BlobPartError, SignaturePart};

fn dxbc(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let header_size = 32 + chunks.len() * 4;
    let chunks_size: usize = chunks.iter().map(|(_, payload)| 8 + payload.len()).sum();
    let total_size = header_size + chunks_size;
    let mut data = vec![0; total_size];
    data[..4].copy_from_slice(b"DXBC");
    data[24..28].copy_from_slice(&(total_size as u32).to_le_bytes());
    data[28..32].copy_from_slice(&(chunks.len() as u32).to_le_bytes());

    let mut chunk_offset = header_size;
    for (index, (tag, payload)) in chunks.iter().enumerate() {
        let table_offset = 32 + index * 4;
        data[table_offset..table_offset + 4].copy_from_slice(&(chunk_offset as u32).to_le_bytes());
        data[chunk_offset..chunk_offset + 4].copy_from_slice(*tag);
        data[chunk_offset + 4..chunk_offset + 8]
            .copy_from_slice(&(payload.len() as u32).to_le_bytes());
        data[chunk_offset + 8..chunk_offset + 8 + payload.len()].copy_from_slice(payload);
        chunk_offset += 8 + payload.len();
    }

    data
}

#[test]
fn input_signature_selects_only_isgn_payload() {
    let container = dxbc(&[(b"RDEF", b"ignored"), (b"ISGN", b"input")]);

    let sections = get_signature_sections(&container, SignaturePart::Input)
        .expect("the single ISGN chunk should be selected");

    assert_eq!(
        sections.len(),
        1,
        "Wine selects exactly one input signature"
    );
    assert_eq!(
        sections[0].tag, *b"ISGN",
        "the input tag should be retained"
    );
    assert_eq!(
        sections[0].data, b"input",
        "the returned data should be the payload"
    );
}

#[test]
fn output_signature_accepts_osgn_and_osg5() {
    for tag in [b"OSGN", b"OSG5"] {
        let container = dxbc(&[(tag, b"output")]);

        let sections = get_signature_sections(&container, SignaturePart::Output)
            .expect("Wine treats both OSGN and OSG5 as output signatures");

        assert_eq!(
            sections[0].tag, *tag,
            "the matching output tag should be retained"
        );
        assert_eq!(
            sections[0].data, b"output",
            "output payload should be returned unchanged"
        );
    }
}

#[test]
fn combined_signature_preserves_container_order() {
    let container = dxbc(&[(b"OSGN", b"out"), (b"ISGN", b"in")]);

    let sections = get_signature_sections(&container, SignaturePart::InputAndOutput)
        .expect("one input and one output signature should satisfy the combined part");

    assert_eq!(
        sections.len(),
        2,
        "combined extraction should contain both sections"
    );
    assert_eq!(
        sections[0].tag, *b"OSGN",
        "Wine preserves source section order"
    );
    assert_eq!(
        sections[1].tag, *b"ISGN",
        "Wine preserves source section order"
    );
}

#[test]
fn missing_or_duplicate_required_signatures_fail() {
    let missing = dxbc(&[(b"ISGN", b"in")]);
    assert_eq!(
        get_signature_sections(&missing, SignaturePart::Output),
        Err(BlobPartError::Failure),
        "an absent output signature should map to Wine's E_FAIL behavior"
    );

    let duplicate_outputs = dxbc(&[(b"ISGN", b"in"), (b"OSGN", b"out"), (b"OSG5", b"out5")]);
    assert_eq!(
        get_signature_sections(&duplicate_outputs, SignaturePart::Output),
        Err(BlobPartError::Failure),
        "multiple output candidates violate Wine's exact-one rule"
    );

    assert_eq!(
        get_signature_sections(&duplicate_outputs, SignaturePart::InputAndOutput),
        Err(BlobPartError::Failure),
        "the combined part requires exactly two selected signature chunks"
    );
}

#[test]
fn short_buffer_is_an_invalid_call() {
    assert_eq!(
        get_signature_sections(b"DXBC", SignaturePart::Input),
        Err(BlobPartError::InvalidCall),
        "a buffer shorter than the DXBC header should be invalid"
    );
}

#[test]
fn bad_magic_fails_parsing() {
    let mut bad_magic = dxbc(&[(b"ISGN", b"input")]);
    bad_magic[..4].copy_from_slice(b"NOPE");
    assert_eq!(
        get_signature_sections(&bad_magic, SignaturePart::Input),
        Err(BlobPartError::Failure),
        "a full-size buffer with a non-DXBC signature should fail parsing"
    );
}

#[test]
fn out_of_range_section_offset_fails_parsing() {
    let mut bad_offset = dxbc(&[(b"ISGN", b"input")]);
    bad_offset[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        get_signature_sections(&bad_offset, SignaturePart::Input),
        Err(BlobPartError::Failure),
        "an out-of-range section offset should fail parsing"
    );
}

#[test]
fn payload_beyond_container_fails_parsing() {
    let mut bad_payload_size = dxbc(&[(b"ISGN", b"input")]);
    let chunk_offset = u32::from_le_bytes(
        bad_payload_size[32..36]
            .try_into()
            .expect("section offset is four bytes"),
    ) as usize;
    bad_payload_size[chunk_offset + 4..chunk_offset + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        get_signature_sections(&bad_payload_size, SignaturePart::Input),
        Err(BlobPartError::Failure),
        "a payload extending beyond the declared container should fail parsing"
    );
}
