//! Cases observed against Wine 11.22 (`ImageAddCertificate` / `ImageRemoveCertificate`)
//! in a podman container, using probes under `target/imagehlp-probe`.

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

fn certificate(length: u32, marker: u8) -> Vec<u8> {
    let mut bytes = vec![marker; length as usize];
    bytes[..4].copy_from_slice(&length.to_le_bytes());
    bytes
}

#[test]
fn add_with_zero_offset_keeps_the_stale_directory_size_like_wine() {
    let mut image = pe_image(513);
    image[0xDC..0xE0].copy_from_slice(&15u32.to_le_bytes());

    assert_eq!(add_certificate(&mut image, &certificate(16, 0xB2)), Ok(0));
    assert_eq!(image.len(), 529, "certificate is appended at end of file");
    assert_eq!(le32(&image[0xD8..]), 513, "offset is the old file size");
    assert_eq!(
        le32(&image[0xDC..]),
        0x1F,
        "Wine adds 16 to the stale size 15"
    );
}

#[test]
fn add_after_unpadded_record_leaves_a_zero_gap_and_unpadded_size() {
    let mut image = pe_image(527);
    image[0xD8..0xDC].copy_from_slice(&512u32.to_le_bytes());
    image[0xDC..0xE0].copy_from_slice(&15u32.to_le_bytes());
    image[512..527].copy_from_slice(&certificate(15, 0xA1));

    assert_eq!(add_certificate(&mut image, &certificate(16, 0xB2)), Ok(1));
    assert_eq!(image.len(), 544);
    assert_eq!(image[527], 0, "padding byte of the first record");
    assert_eq!(le32(&image[0xDC..]), 0x1F);
}

#[test]
fn removing_the_last_record_truncates_but_keeps_the_remaining_size() {
    let mut image = pe_image(0x200);
    for (length, marker) in [(16, 0xA1), (24, 0xB2)] {
        add_certificate(&mut image, &certificate(length, marker)).expect("add succeeds");
    }
    remove_certificate(&mut image, 1).expect("remove succeeds");

    assert_eq!(image.len(), 0x200);
    assert_eq!(le32(&image[0xD8..]), 0x200);
    assert_eq!(
        le32(&image[0xDC..]),
        16,
        "directory still lists the first record"
    );
    assert!(
        remove_certificate(&mut image, 0).is_err(),
        "the listed record is past the end of the file"
    );
}

#[test]
fn removing_the_only_record_not_at_eof_clears_the_directory_and_keeps_bytes() {
    let mut image = pe_image(0x200);
    add_certificate(&mut image, &certificate(16, 0xA1)).expect("add succeeds");
    image.extend_from_slice(&[0x7A; 8]);

    remove_certificate(&mut image, 0).expect("remove succeeds");
    assert_eq!(image.len(), 0x218, "file is not trimmed");
    assert_eq!(le32(&image[0xD8..]), 0);
    assert_eq!(le32(&image[0xDC..]), 0);
    let checksum = check_sum_mapped_file(&image, image.len() as u32).expect("valid headers");
    assert_eq!(checksum.header_sum, checksum.check_sum);
}

#[test]
fn add_with_unreadable_headers_appends_then_fails_like_wine() {
    let mut image = pe_image(513);
    image[..2].copy_from_slice(b"XX");

    assert_eq!(
        add_certificate(&mut image, &certificate(16, 0xB2)),
        Err(CertificateError::Failed)
    );
    assert_eq!(
        image.len(),
        529,
        "Wine appends before failing to update headers"
    );
    assert_eq!(&image[513..], certificate(16, 0xB2).as_slice());
}
