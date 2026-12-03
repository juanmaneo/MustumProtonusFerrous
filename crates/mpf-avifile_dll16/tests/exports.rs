use mpf_avifile_dll16::{
    CLSID_AVISIMPLEUNMARSHAL, IID_IAVIEDITSTREAM, IID_IAVIFILE, IID_IAVISTREAM, IID_IGETFRAME,
};

fn guid_bytes(words: [u32; 4]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[test]
fn exported_guid_variables_match_avifile_dll16_spec_words() {
    // avifile.dll16.spec declares these as `variable` entries; winebuild emits each word as a .long.
    assert_eq!(IID_IAVISTREAM, [0x0002_0021, 0, 0xc0, 0x4600_0000]);
    assert_eq!(IID_IAVIFILE, [0x0002_0020, 0, 0xc0, 0x4600_0000]);
    assert_eq!(IID_IAVIEDITSTREAM, [0x0002_0024, 0, 0xc0, 0x4600_0000]);
    assert_eq!(IID_IGETFRAME, [0x0002_0023, 0, 0xc0, 0x4600_0000]);
    assert_eq!(
        CLSID_AVISIMPLEUNMARSHAL,
        [0x0002_0009, 0, 0xc0, 0x4600_0000]
    );
}

#[test]
fn exported_iavistream_words_encode_the_standard_guid_bytes() {
    // {00020021-0000-0000-C000-000000000046} in its in-memory little-endian GUID layout.
    assert_eq!(
        guid_bytes(IID_IAVISTREAM),
        [0x21, 0x00, 0x02, 0x00, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]
    );
}
