//! `_fetch_versioninfo` and the `VS_FIXEDFILEINFO` lookup from
//! `dlls/version/version.c`. The wide block is the `rsrc_section` fixture of
//! `dlls/version/tests/info.c` (`test_VerQueryValue_EmptyData`).

mod common;

use common::{put_words, version_block, version_block_of_len, FakeFs};
use mpf_version::{
    fetch_fixed_file_info, fetch_version_block, fixed_file_info, FixedFileInfo, VS_FFI_SIGNATURE,
};

const PATH: &[u8] = br"C:\app\app.dll";

fn rsrc_section_block() -> Vec<u8> {
    let mut block = vec![0u8; 320];
    block[..2].copy_from_slice(&320u16.to_le_bytes());
    block[2..4].copy_from_slice(&0x34u16.to_le_bytes());
    for (i, unit) in "VS_VERSION_INFO\0\0".encode_utf16().enumerate() {
        block[6 + 2 * i..8 + 2 * i].copy_from_slice(&unit.to_le_bytes());
    }
    put_words(
        &mut block,
        0x28,
        &[
            0xfeef_04bd,
            0x0001_0000,
            0x0001_0000,
            0,
            0x0001_0000,
            1,
            0,
            0,
            4,
            1,
            0,
            0x01d1_a019,
            0xac75_4c50,
        ],
    );
    block
}

fn rsrc_section_info() -> FixedFileInfo {
    FixedFileInfo {
        signature: VS_FFI_SIGNATURE,
        struc_version: 0x0001_0000,
        file_version_ms: 0x0001_0000,
        file_version_ls: 0,
        product_version_ms: 0x0001_0000,
        product_version_ls: 1,
        file_flags_mask: 0,
        file_flags: 0,
        file_os: 4,
        file_type: 1,
        file_subtype: 0,
        file_date_ms: 0x01d1_a019,
        file_date_ls: 0xac75_4c50,
    }
}

#[test]
fn wide_version_block_reads_fixed_info_at_0x28() {
    let block = rsrc_section_block();

    assert_eq!(fixed_file_info(&block), Some(rsrc_section_info()));
}

#[test]
fn narrow_version_block_reads_fixed_info_at_0x14() {
    let block = version_block(0x0001_0000, 7, 1, 2);

    assert_eq!(
        fixed_file_info(&block),
        Some(FixedFileInfo {
            signature: VS_FFI_SIGNATURE,
            struc_version: 0x0001_0000,
            file_version_ms: 0x0001_0000,
            file_version_ls: 7,
            product_version_ms: 0x0001_0000,
            product_version_ls: 1,
            file_flags_mask: 0,
            file_flags: 0,
            file_os: 4,
            file_type: 1,
            file_subtype: 2,
            file_date_ms: 0,
            file_date_ls: 0,
        })
    );
}

#[test]
fn fetch_fixed_file_info_reads_wide_block_from_file() {
    let mut fs = FakeFs::default().with_file(PATH, 0, Some(rsrc_section_block()));

    assert_eq!(
        fetch_fixed_file_info(&mut fs, PATH),
        Some(rsrc_section_info())
    );
}

#[test]
fn fetch_version_block_retries_with_declared_length() {
    let mut fs = FakeFs::default().with_file(
        PATH,
        0,
        Some(version_block_of_len(1500, 0x0001_0000, 0, 1, 0)),
    );

    let block = fetch_version_block(&mut fs, PATH);

    assert_eq!(block.as_ref().map(Vec::len), Some(1500));
    assert_eq!(fs.version_capacities, vec![1000, 1500]);
    assert_eq!(
        fetch_fixed_file_info(&mut fs, PATH).map(|info| info.file_version_ms),
        Some(0x0001_0000)
    );
}

#[test]
fn fetch_version_block_keeps_first_read_when_block_fits() {
    let mut fs = FakeFs::default().with_file(PATH, 0, Some(version_block(2, 0, 1, 0)));

    let block = fetch_version_block(&mut fs, PATH);

    assert_eq!(block.as_ref().map(Vec::len), Some(72));
    assert_eq!(fs.version_capacities, vec![1000]);
}

#[test]
fn fetch_version_block_missing_file_returns_none() {
    let mut fs = FakeFs::default();

    assert_eq!(fetch_version_block(&mut fs, PATH), None);
    assert_eq!(fetch_fixed_file_info(&mut fs, PATH), None);
    assert_eq!(fs.version_capacities, vec![1000, 1000]);
}

#[test]
fn file_without_version_resource_returns_none() {
    let mut fs = FakeFs::default().with_file(PATH, 0, None);

    assert_eq!(fetch_version_block(&mut fs, PATH), None);
    assert_eq!(fetch_fixed_file_info(&mut fs, PATH), None);
}

#[test]
fn block_shorter_than_length_word_returns_none() {
    let mut fs = FakeFs::default().with_file(PATH, 0, Some(vec![0x40]));

    assert_eq!(fetch_version_block(&mut fs, PATH), None);
}

#[test]
fn structure_past_declared_block_end_returns_none() {
    let mut block = vec![0u8; 40];
    block[..2].copy_from_slice(&40u16.to_le_bytes());
    let mut fs = FakeFs::default().with_file(PATH, 0, Some(block));

    assert_eq!(fetch_fixed_file_info(&mut fs, PATH), None);
}
