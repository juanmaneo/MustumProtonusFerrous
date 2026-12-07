//! Blob part and strip checks of Wine's `dlls/d3dcompiler_43/blob.c`, and the blob functions that
//! use them: `D3DCreateBlob`, `D3DGetBlobPart`, `D3DStripShader` and the signature and debug-info
//! getters.

use crate::dxbc::{parse_dxbc, serialize_dxbc, DxbcError, Section};
use crate::hresult::{D3DERR_INVALIDCALL, E_FAIL};

// BEGIN GENERATED: consts-blob
pub const D3DCOMPILER_STRIP_REFLECTION_DATA: u32 = 0x1;
pub const D3DCOMPILER_STRIP_DEBUG_INFO: u32 = 0x2;
pub const D3D_BLOB_INPUT_SIGNATURE_BLOB: u32 = 0x0;
pub const D3D_BLOB_OUTPUT_SIGNATURE_BLOB: u32 = 0x1;
pub const D3D_BLOB_INPUT_AND_OUTPUT_SIGNATURE_BLOB: u32 = 0x2;
pub const D3D_BLOB_PATCH_CONSTANT_SIGNATURE_BLOB: u32 = 0x3;
pub const D3D_BLOB_ALL_SIGNATURE_BLOB: u32 = 0x4;
pub const D3D_BLOB_DEBUG_INFO: u32 = 0x5;
pub const D3D_BLOB_LEGACY_SHADER: u32 = 0x6;
pub const D3D_BLOB_XNA_PREPASS_SHADER: u32 = 0x7;
pub const D3D_BLOB_XNA_SHADER: u32 = 0x8;
pub const D3D_BLOB_DEBUG_NAME: u32 = 0xc;
pub const D3D_BLOB_TEST_ALTERNATE_SHADER: u32 = 0x8000;
pub const D3D_BLOB_TEST_COMPILE_REPORT: u32 = 0x8003;
pub const DXBC_HEADER_SIZE: usize = 0x20;
pub const TAG_AON9: u32 = 0x396e6f41;
pub const TAG_DXBC: u32 = 0x43425844;
pub const TAG_ISGN: u32 = 0x4e475349;
pub const TAG_OSGN: u32 = 0x4e47534f;
pub const TAG_OSG5: u32 = 0x3547534f;
pub const TAG_PCSG: u32 = 0x47534350;
pub const TAG_RDEF: u32 = 0x46454452;
pub const TAG_SDBG: u32 = 0x47424453;
pub const TAG_STAT: u32 = 0x54415453;
pub const TAG_XNAP: u32 = 0x50414e58;
pub const TAG_XNAS: u32 = 0x53414e58;
// END GENERATED: consts-blob

/// `check_blob_part`: whether a DXBC section with `tag` belongs to blob `part`.
pub fn check_blob_part(tag: u32, part: u32) -> bool {
    match part {
        D3D_BLOB_INPUT_SIGNATURE_BLOB => tag == TAG_ISGN,
        D3D_BLOB_OUTPUT_SIGNATURE_BLOB => matches!(tag, TAG_OSGN | TAG_OSG5),
        D3D_BLOB_INPUT_AND_OUTPUT_SIGNATURE_BLOB => matches!(tag, TAG_ISGN | TAG_OSGN | TAG_OSG5),
        D3D_BLOB_PATCH_CONSTANT_SIGNATURE_BLOB => tag == TAG_PCSG,
        D3D_BLOB_ALL_SIGNATURE_BLOB => matches!(tag, TAG_ISGN | TAG_OSGN | TAG_OSG5 | TAG_PCSG),
        D3D_BLOB_DEBUG_INFO => tag == TAG_SDBG,
        D3D_BLOB_LEGACY_SHADER => tag == TAG_AON9,
        D3D_BLOB_XNA_PREPASS_SHADER => tag == TAG_XNAP,
        D3D_BLOB_XNA_SHADER => tag == TAG_XNAS,
        _ => false,
    }
}

/// `check_blob_strip`: whether a section with `tag` is kept when stripping with `flags`.
pub fn check_blob_strip(tag: u32, flags: u32) -> bool {
    match tag {
        TAG_RDEF | TAG_STAT => (flags & D3DCOMPILER_STRIP_REFLECTION_DATA) == 0,
        TAG_SDBG => (flags & D3DCOMPILER_STRIP_DEBUG_INFO) == 0,
        _ => true,
    }
}

/// The switch in `d3dcompiler_get_blob_part`: a part that needs one, two or three signature
/// sections keeps `section_count` only when it matches, and becomes 0 otherwise. Parts that
/// switch does not handle keep `section_count` unchanged.
pub fn blob_part_section_count(part: u32, section_count: u32) -> u32 {
    let expected = match part {
        D3D_BLOB_INPUT_SIGNATURE_BLOB
        | D3D_BLOB_OUTPUT_SIGNATURE_BLOB
        | D3D_BLOB_PATCH_CONSTANT_SIGNATURE_BLOB
        | D3D_BLOB_DEBUG_INFO
        | D3D_BLOB_LEGACY_SHADER
        | D3D_BLOB_XNA_PREPASS_SHADER
        | D3D_BLOB_XNA_SHADER => 1,
        D3D_BLOB_INPUT_AND_OUTPUT_SIGNATURE_BLOB => 2,
        D3D_BLOB_ALL_SIGNATURE_BLOB => 3,
        _ => return section_count,
    };
    if section_count == expected {
        section_count
    } else {
        0
    }
}

/// The range rule of `d3dcompiler_get_blob_part`: parts past the last test part, and the gap
/// between the test parts and `D3D_BLOB_DEBUG_NAME`.
pub fn blob_part_out_of_range(part: u32) -> bool {
    part > D3D_BLOB_TEST_COMPILE_REPORT
        || (part < D3D_BLOB_TEST_ALTERNATE_SHADER && part > D3D_BLOB_DEBUG_NAME)
}

/// The argument checks of `d3dcompiler_get_blob_part`. `data` is `None` for a null pointer,
/// and its length is the DXBC size. `flags` must be zero, `has_blob` is whether the output
/// pointer is set, and `part` must be in range.
pub fn get_blob_part_args_valid(
    data: Option<&[u8]>,
    part: u32,
    flags: u32,
    has_blob: bool,
) -> bool {
    let Some(data) = data else {
        return false;
    };
    data.len() >= DXBC_HEADER_SIZE && flags == 0 && has_blob && !blob_part_out_of_range(part)
}

/// An `ID3DBlob`: the owned bytes that the blob functions return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    bytes: Vec<u8>,
}

impl Blob {
    pub(crate) fn from_vec(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// The blob's bytes, as `ID3DBlob::GetBufferPointer` and `GetBufferSize` expose them.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The blob's bytes, writable in place.
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

/// Errors of the blob functions. [`BlobError::hresult`] gives the HRESULT that Wine returns.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BlobError {
    /// The container is shorter than its 32-byte header.
    #[error("DXBC data of {len} bytes is shorter than its 32-byte header")]
    DataTooSmall { len: usize },
    /// The `flags` argument of `D3DGetBlobPart` is not zero.
    #[error("blob flags {0:#x} must be zero")]
    NonzeroFlags(u32),
    /// The part is outside the ranges that `d3dcompiler_get_blob_part` accepts.
    #[error("blob part {0:#x} is out of range")]
    InvalidPart(u32),
    /// The container is malformed (see [`DxbcError`]).
    #[error("DXBC container is malformed")]
    Parse(#[source] DxbcError),
    /// The container has no section for the part.
    #[error("no DXBC section matches blob part {0:#x}")]
    NoMatchingSections(u32),
    /// The selected sections could not be written as a new container.
    #[error("cannot serialise the selected DXBC sections")]
    Serialize(#[source] DxbcError),
}

impl BlobError {
    /// The HRESULT that Wine returns: `D3DERR_INVALIDCALL` for bad arguments, and `E_FAIL` for a
    /// container that cannot give the part.
    #[must_use]
    pub fn hresult(&self) -> u32 {
        match self {
            Self::DataTooSmall { .. } | Self::NonzeroFlags(_) | Self::InvalidPart(_) => {
                D3DERR_INVALIDCALL
            }
            Self::Parse(_) | Self::NoMatchingSections(_) | Self::Serialize(_) => E_FAIL,
        }
    }
}

/// `D3DCreateBlob`: a zero-filled blob of `size` bytes. Wine's check for a NULL out-pointer has
/// no counterpart here, because the blob is always returned.
pub fn create_blob(size: usize) -> Blob {
    Blob::from_vec(vec![0; size])
}

/// `D3DGetBlobPart`: the blob `part` of the DXBC container `data`. Signature parts are rebuilt
/// as a new container from their matching sections. Debug info, legacy and XNA shaders give the
/// section's own payload when the container has exactly one such section.
///
/// # Errors
///
/// Returns [`BlobError::DataTooSmall`], [`BlobError::NonzeroFlags`] or
/// [`BlobError::InvalidPart`] for bad arguments, and [`BlobError::Parse`],
/// [`BlobError::NoMatchingSections`] or [`BlobError::Serialize`] when the container cannot
/// give the part.
pub fn get_blob_part(data: &[u8], part: u32, flags: u32) -> Result<Blob, BlobError> {
    if data.len() < DXBC_HEADER_SIZE {
        return Err(BlobError::DataTooSmall { len: data.len() });
    }
    if flags != 0 {
        return Err(BlobError::NonzeroFlags(flags));
    }
    if blob_part_out_of_range(part) {
        return Err(BlobError::InvalidPart(part));
    }
    let sections = parse_dxbc(data).map_err(BlobError::Parse)?;
    let selected: Vec<Section<'_>> = sections
        .into_iter()
        .filter(|section| check_blob_part(section.tag(), part))
        .collect();
    // A container's offset table holds at most `u32::MAX` entries, so this never saturates.
    let count = u32::try_from(selected.len()).unwrap_or(u32::MAX);
    if blob_part_section_count(part, count) == 0 {
        return Err(BlobError::NoMatchingSections(part));
    }
    match selected.as_slice() {
        [section]
            if matches!(
                part,
                D3D_BLOB_DEBUG_INFO
                    | D3D_BLOB_LEGACY_SHADER
                    | D3D_BLOB_XNA_PREPASS_SHADER
                    | D3D_BLOB_XNA_SHADER
            ) =>
        {
            Ok(Blob::from_vec(section.data().to_vec()))
        }
        _ => serialize_dxbc(&selected)
            .map(Blob::from_vec)
            .map_err(BlobError::Serialize),
    }
}

/// `D3DStripShader`: a new container with the sections that `flags` does not remove. Unknown
/// flag bits are accepted. A container left with no sections is still a valid 32-byte container.
///
/// # Errors
///
/// Returns [`BlobError::DataTooSmall`] for a container shorter than 32 bytes, and
/// [`BlobError::Parse`] for a malformed one.
pub fn strip_shader(data: &[u8], flags: u32) -> Result<Blob, BlobError> {
    if data.len() < DXBC_HEADER_SIZE {
        return Err(BlobError::DataTooSmall { len: data.len() });
    }
    let sections = parse_dxbc(data).map_err(BlobError::Parse)?;
    let kept: Vec<Section<'_>> = sections
        .into_iter()
        .filter(|section| check_blob_strip(section.tag(), flags))
        .collect();
    serialize_dxbc(&kept)
        .map(Blob::from_vec)
        .map_err(BlobError::Serialize)
}

/// `D3DGetInputSignatureBlob`: the input signature part.
pub fn get_input_signature_blob(data: &[u8]) -> Result<Blob, BlobError> {
    get_blob_part(data, D3D_BLOB_INPUT_SIGNATURE_BLOB, 0)
}

/// `D3DGetOutputSignatureBlob`: the output signature part.
pub fn get_output_signature_blob(data: &[u8]) -> Result<Blob, BlobError> {
    get_blob_part(data, D3D_BLOB_OUTPUT_SIGNATURE_BLOB, 0)
}

/// `D3DGetInputAndOutputSignatureBlob`: the input and output signature parts together.
pub fn get_input_and_output_signature_blob(data: &[u8]) -> Result<Blob, BlobError> {
    get_blob_part(data, D3D_BLOB_INPUT_AND_OUTPUT_SIGNATURE_BLOB, 0)
}

/// `D3DGetDebugInfo`: the debug info part (`SDBG`).
pub fn get_debug_info(data: &[u8]) -> Result<Blob, BlobError> {
    get_blob_part(data, D3D_BLOB_DEBUG_INFO, 0)
}
