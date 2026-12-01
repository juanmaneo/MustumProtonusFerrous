/// `DXBC_HEADER_SIZE` from `d3dcompiler_private.h`: the minimum DXBC size the exports accept.
const DXBC_HEADER_SIZE: usize = 0x20;
/// `TAG_ISGN` from `d3dcompiler_private.h`.
const TAG_ISGN: u32 = 0x4e47_5349;
/// `TAG_OSGN` from `d3dcompiler_private.h`.
const TAG_OSGN: u32 = 0x4e47_534f;
/// `TAG_OSG5` from `d3dcompiler_private.h`.
const TAG_OSG5: u32 = 0x3547_534f;

/// Signature-blob exports implemented by `d3dcompiler_43/blob.c` and exported by the 39 spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureBlobKind {
    /// `D3DGetInputSignatureBlob`: selects `TAG_ISGN` and requires exactly one section.
    Input,
    /// `D3DGetOutputSignatureBlob`: selects `TAG_OSGN`/`TAG_OSG5` and requires one section.
    Output,
    /// `D3DGetInputAndOutputSignatureBlob`: selects input and output signature sections,
    /// requiring exactly two total.
    InputAndOutput,
}

/// Failure returned by the modeled signature-blob selection path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureBlobError {
    /// Wine returns `D3DERR_INVALIDCALL` for a null input, short DXBC buffer, nonzero flags,
    /// or null output-blob pointer.
    InvalidCall,
    /// Wine returns `E_FAIL` when the selected sections do not meet the requested count.
    NoMatchingSections,
}

/// Validate the shared Wine `d3dcompiler_get_blob_part` preconditions and select matching
/// section tags for a signature-blob export.
///
/// `has_data` is whether the input pointer is non-null, `data_size` is the DXBC size, and
/// `has_blob` is whether the output pointer is non-null. Tags are in DXBC section order.
/// This does not parse or serialize DXBC data.
///
/// # Errors
/// Returns [`SignatureBlobError::InvalidCall`] when the arguments fail Wine's checks, or
/// [`SignatureBlobError::NoMatchingSections`] when the selected count is not exactly one or two.
pub fn signature_blob_sections(
    kind: SignatureBlobKind,
    tags: &[u32],
    has_data: bool,
    data_size: usize,
    flags: u32,
    has_blob: bool,
) -> Result<Vec<u32>, SignatureBlobError> {
    if !has_data || data_size < DXBC_HEADER_SIZE || flags != 0 || !has_blob {
        return Err(SignatureBlobError::InvalidCall);
    }

    let selected: Vec<u32> = tags
        .iter()
        .copied()
        .filter(|&tag| match kind {
            SignatureBlobKind::Input => tag == TAG_ISGN,
            SignatureBlobKind::Output => matches!(tag, TAG_OSGN | TAG_OSG5),
            SignatureBlobKind::InputAndOutput => matches!(tag, TAG_ISGN | TAG_OSGN | TAG_OSG5),
        })
        .collect();

    let expected_count = match kind {
        SignatureBlobKind::Input | SignatureBlobKind::Output => 1,
        SignatureBlobKind::InputAndOutput => 2,
    };
    if selected.len() != expected_count {
        return Err(SignatureBlobError::NoMatchingSections);
    }
    Ok(selected)
}
