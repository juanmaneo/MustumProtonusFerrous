//! Public tests for Wine `RtlImageNtHeader` behavior.

use std::mem::size_of;

use mpf_ntdll::image::rtl_image_nt_header;

const DOS_SIGNATURE: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const DOS_HEADER_SIZE: usize = 0x40;
const E_LFANEW_OFFSET: usize = 0x3C;

fn image_with_nt_signature(nt_header_offset: usize) -> Vec<u8> {
    let mut image_bytes = vec![0; nt_header_offset + size_of::<u32>()];
    image_bytes[..size_of::<u16>()].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    image_bytes[E_LFANEW_OFFSET..DOS_HEADER_SIZE]
        .copy_from_slice(&(nt_header_offset as u32).to_le_bytes());
    image_bytes[nt_header_offset..nt_header_offset + size_of::<u32>()]
        .copy_from_slice(&NT_SIGNATURE.to_le_bytes());
    image_bytes
}

#[test]
fn rtl_image_nt_header_returns_the_nt_signature_offset_without_validating_the_rest() {
    let image_bytes = image_with_nt_signature(DOS_HEADER_SIZE);

    assert_eq!(
        rtl_image_nt_header(Some(&image_bytes)),
        Some(DOS_HEADER_SIZE)
    );
}

#[test]
fn rtl_image_nt_header_accepts_an_nt_signature_at_a_nondefault_offset() {
    let nt_header_offset = 0x80;
    let image_bytes = image_with_nt_signature(nt_header_offset);

    assert_eq!(
        rtl_image_nt_header(Some(&image_bytes)),
        Some(nt_header_offset)
    );
}

#[test]
fn rtl_image_nt_header_rejects_invalid_signatures() {
    let mut invalid_dos_image = image_with_nt_signature(DOS_HEADER_SIZE);
    invalid_dos_image[..size_of::<u16>()].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(rtl_image_nt_header(Some(&invalid_dos_image)), None);

    let mut invalid_nt_image = image_with_nt_signature(DOS_HEADER_SIZE);
    invalid_nt_image[DOS_HEADER_SIZE..DOS_HEADER_SIZE + size_of::<u32>()]
        .copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(rtl_image_nt_header(Some(&invalid_nt_image)), None);
}

#[test]
fn rtl_image_nt_header_returns_none_for_missing_or_truncated_backing() {
    assert_eq!(rtl_image_nt_header(None), None);
    assert_eq!(rtl_image_nt_header(Some(&[])), None);

    let mut short_dos_header = [0; DOS_HEADER_SIZE - 1];
    short_dos_header[..size_of::<u16>()].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    assert_eq!(rtl_image_nt_header(Some(&short_dos_header)), None);

    let mut short_nt_signature = vec![0; DOS_HEADER_SIZE + size_of::<u32>() - 1];
    short_nt_signature[..size_of::<u16>()].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    short_nt_signature[E_LFANEW_OFFSET..DOS_HEADER_SIZE]
        .copy_from_slice(&(DOS_HEADER_SIZE as u32).to_le_bytes());
    short_nt_signature[DOS_HEADER_SIZE..].copy_from_slice(&[0x50, 0x45, 0]);
    assert_eq!(rtl_image_nt_header(Some(&short_nt_signature)), None);
}

#[test]
fn rtl_image_nt_header_rejects_out_of_range_unsigned_offsets() {
    let mut out_of_range_image = vec![0; DOS_HEADER_SIZE];
    out_of_range_image[..size_of::<u16>()].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    out_of_range_image[E_LFANEW_OFFSET..DOS_HEADER_SIZE]
        .copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    assert_eq!(rtl_image_nt_header(Some(&out_of_range_image)), None);

    out_of_range_image[E_LFANEW_OFFSET..DOS_HEADER_SIZE].copy_from_slice(&0x1000u32.to_le_bytes());
    assert_eq!(rtl_image_nt_header(Some(&out_of_range_image)), None);
}
