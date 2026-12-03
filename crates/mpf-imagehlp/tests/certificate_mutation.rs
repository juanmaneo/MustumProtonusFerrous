use mpf_imagehlp::{add_certificate, check_sum_mapped_file, remove_certificate, CertificateError};

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().expect("four-byte field"))
}

fn pe_image(len: usize) -> Vec<u8> {
    let mut image = vec![0; len];
    image[..2].copy_from_slice(b"MZ");
    image[60..64].copy_from_slice(&0x40u32.to_le_bytes());
    image[0x40..0x44].copy_from_slice(b"PE\0\0");
    image[0x58..0x5A].copy_from_slice(&0x10Bu16.to_le_bytes());
    image
}

/// A PE32 image whose security directory lists one certificate of `length` bytes at
/// 0x140, of type 2 and revision 0x200.
fn signed_image(length: u32) -> Vec<u8> {
    let mut image = pe_image(0x140 + length as usize);
    image[0xD8..0xDC].copy_from_slice(&0x140u32.to_le_bytes());
    image[0xDC..0xE0].copy_from_slice(&length.to_le_bytes());
    image[0x140..0x144].copy_from_slice(&length.to_le_bytes());
    image[0x144..0x146].copy_from_slice(&0x200u16.to_le_bytes());
    image[0x146..0x148].copy_from_slice(&2u16.to_le_bytes());
    image
}

fn certificate(length: u32, marker: u8) -> Vec<u8> {
    let mut certificate = vec![marker; length as usize];
    certificate[..4].copy_from_slice(&length.to_le_bytes());
    certificate
}

#[test]
fn add_certificate_appends_padded_records_and_returns_the_table_index() {
    let mut image = pe_image(0x200);
    let original_len = image.len();

    assert_eq!(add_certificate(&mut image, &certificate(15, 0xA1)), Ok(0));
    assert_eq!(add_certificate(&mut image, &certificate(16, 0xB2)), Ok(1));
    assert_eq!(image.len(), original_len + 32);
    assert_eq!(le32(&image[0xD8..]), 0x200);
    assert_eq!(le32(&image[0xDC..]), 32);
    assert_eq!(&image[0x200..0x20F], certificate(15, 0xA1).as_slice());
    assert_eq!(image[0x20F], 0);
    assert_eq!(&image[0x210..0x220], certificate(16, 0xB2).as_slice());
    let checksum = check_sum_mapped_file(&image, image.len() as u32)
        .expect("added image retains valid PE headers");
    assert_eq!(checksum.header_sum, checksum.check_sum);
}

#[test]
fn remove_certificate_shifts_later_records_and_clears_last_table() {
    let mut image = pe_image(0x200);
    add_certificate(&mut image, &certificate(16, 0xA1))
        .expect("certificate operation should succeed");
    add_certificate(&mut image, &certificate(24, 0xB2))
        .expect("certificate operation should succeed");
    assert_eq!(image.len(), 0x228);

    remove_certificate(&mut image, 0).expect("certificate operation should succeed");
    assert_eq!(image.len(), 0x218);
    assert_eq!(le32(&image[0xDC..]), 24);
    assert_eq!(&image[0x200..0x218], certificate(24, 0xB2).as_slice());

    remove_certificate(&mut image, 0).expect("certificate operation should succeed");
    assert_eq!(image.len(), 0x200);
    assert_eq!(le32(&image[0xD8..]), 0);
    assert_eq!(le32(&image[0xDC..]), 0);
}

#[test]
fn add_rejects_trailing_bytes_that_do_not_form_a_certificate() {
    let mut image = signed_image(16);
    image.resize(0x160, 0);
    image[0xDC..0xE0].copy_from_slice(&32u32.to_le_bytes());
    let before = image.clone();

    assert_eq!(
        add_certificate(&mut image, &certificate(16, 0xA1)),
        Err(CertificateError::Failed),
        "trailing zero bytes are read as an invalid record, not free space"
    );
    assert_eq!(image, before, "invalid table must not be modified");
}

#[test]
fn add_requires_existing_certificate_table_at_end_of_file() {
    let mut image = signed_image(16);
    image.resize(0x200, 0xCC);
    let before = image.clone();

    assert_eq!(
        add_certificate(&mut image, &certificate(16, 0xA1)),
        Err(CertificateError::Failed)
    );
    assert_eq!(image, before);
}

#[test]
fn removing_the_last_of_several_records_truncates_at_the_table_start() {
    let mut image = pe_image(0x200);
    add_certificate(&mut image, &certificate(16, 0xA1))
        .expect("certificate operation should succeed");
    add_certificate(&mut image, &certificate(24, 0xB2))
        .expect("certificate operation should succeed");

    remove_certificate(&mut image, 1).expect("certificate operation should succeed");
    assert_eq!(image.len(), 0x200);
    assert_eq!(le32(&image[0xD8..]), 0x200);
    assert_eq!(le32(&image[0xDC..]), 16);
}

#[test]
fn remove_invalid_index_does_not_change_the_image() {
    let mut image = signed_image(16);
    let before = image.clone();
    assert_eq!(
        remove_certificate(&mut image, 1),
        Err(CertificateError::Failed)
    );
    assert_eq!(image, before);
}
