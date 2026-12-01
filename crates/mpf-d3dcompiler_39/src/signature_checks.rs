//! Focused behavior cases traced to Wine's shared `d3dcompiler_43/blob.c` implementation.

use super::*;

const ISGN: u32 = 0x4e47_5349;
const OSGN: u32 = 0x4e47_534f;
const OSG5: u32 = 0x3547_534f;
const RDEF: u32 = 0x4645_4452;

#[test]
fn input_export_selects_only_the_single_isgn_section() {
    assert_eq!(
        signature_blob_sections(
            SignatureBlobKind::Input,
            &[RDEF, ISGN, OSGN],
            true,
            0x20,
            0,
            true,
        ),
        Ok(vec![ISGN]),
        "input signature export should retain only TAG_ISGN",
    );
}

#[test]
fn output_export_accepts_osgn_or_osg5() {
    assert_eq!(
        signature_blob_sections(SignatureBlobKind::Output, &[OSG5], true, 0x20, 0, true),
        Ok(vec![OSG5]),
        "output signature export should accept the newer TAG_OSG5 section",
    );
}

#[test]
fn combined_export_requires_two_output_and_input_sections() {
    assert_eq!(
        signature_blob_sections(
            SignatureBlobKind::InputAndOutput,
            &[ISGN, OSGN],
            true,
            0x20,
            0,
            true,
        ),
        Ok(vec![ISGN, OSGN]),
        "combined signature export should retain its input and output sections",
    );
}

#[test]
fn combined_export_rejects_missing_or_extra_signature_sections() {
    for tags in [&[ISGN][..], &[ISGN, OSGN, OSG5][..]] {
        assert_eq!(
            signature_blob_sections(SignatureBlobKind::InputAndOutput, tags, true, 0x20, 0, true),
            Err(SignatureBlobError::NoMatchingSections),
            "combined signature export should fail unless exactly two sections match",
        );
    }
}

#[test]
fn signature_exports_reject_each_invalid_shared_argument() {
    let invalid_arguments = [
        (false, 0x20, 0, true),
        (true, 0x1f, 0, true),
        (true, 0x20, 1, true),
        (true, 0x20, 0, false),
    ];
    for (has_data, data_size, flags, has_blob) in invalid_arguments {
        assert_eq!(
            signature_blob_sections(
                SignatureBlobKind::Input,
                &[ISGN],
                has_data,
                data_size,
                flags,
                has_blob,
            ),
            Err(SignatureBlobError::InvalidCall),
            "Wine argument checks should reject null/short input, nonzero flags, and null output",
        );
    }
}
