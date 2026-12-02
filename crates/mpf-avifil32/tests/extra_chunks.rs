use mpf_avifil32::{AviError, ExtraChunks};

#[test]
fn retained_chunk_preserves_size_and_reads_only_payload() {
    let mut chunks = ExtraChunks::default();
    chunks
        .read_chunk_data(0x6162_6364, &[1, 2, 3], false, false)
        .expect("a retained chunk should be stored");

    let mut output = [0xEE; 4];
    assert_eq!(chunks.read_chunk(0x6162_6364, Some(&mut output)), Ok(3));
    assert_eq!(output, [1, 2, 3, 0xEE]);
}

#[test]
fn requested_chunk_and_padding_chunks_are_not_appended() {
    let mut chunks = ExtraChunks::default();
    chunks
        .read_chunk_data(0x6162_6364, &[1, 2], true, false)
        .expect("a padding chunk should be ignored");
    chunks
        .read_chunk_data(0x6566_6768, &[3, 4], false, true)
        .expect("the requested chunk should end traversal without being retained");
    assert_eq!(chunks.read_chunk(0x6162_6364, None), Err(AviError::NoData));
    assert_eq!(chunks.read_chunk(0x6566_6768, None), Err(AviError::NoData));
}
