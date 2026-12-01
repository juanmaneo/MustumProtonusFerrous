//! A bounded port of the signature-part selection in Wine's `dlls/d3dcompiler_43/blob.c`.
//!
//! It parses a DXBC chunk table and applies the tag and count rules of
//! `d3dcompiler_get_blob_part` (`check_blob_part` plus the per-part count check) for the
//! input, output, and input-and-output signature parts. It returns the selected chunks as
//! Rust values. It does not build a new DXBC blob, and it does not implement the COM blob
//! API (`D3DCreateBlob`, `ID3DBlob`).

/// `D3DERR_INVALIDCALL` from `d3dcompiler.h`.
const D3DERR_INVALIDCALL: u32 = 0x8876_086c;
/// `E_FAIL` from `winerror.h`.
const E_FAIL: u32 = 0x8000_4005;

const DXBC_HEADER_SIZE: usize = 32;
const DXBC_MAGIC: &[u8; 4] = b"DXBC";
/// Offset of the total-size field in the DXBC header.
const TOTAL_SIZE_OFFSET: usize = 24;
/// Offset of the chunk-count field in the DXBC header.
const CHUNK_COUNT_OFFSET: usize = 28;
const CHUNK_OFFSET_SIZE: usize = 4;
const CHUNK_HEADER_SIZE: usize = 8;

/// The signature parts of `D3DGetBlobPart` that this slice covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignaturePart {
    /// `D3D_BLOB_INPUT_SIGNATURE_BLOB`: exactly one `ISGN` chunk.
    Input,
    /// `D3D_BLOB_OUTPUT_SIGNATURE_BLOB`: exactly one `OSGN` or `OSG5` chunk.
    Output,
    /// `D3D_BLOB_INPUT_AND_OUTPUT_SIGNATURE_BLOB`: exactly two chunks, input and output.
    InputAndOutput,
}

/// The failure classes of `D3DGetBlobPart`, with their Wine HRESULTs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlobPartError {
    /// Wine returns `D3DERR_INVALIDCALL` for a short buffer or non-zero flags.
    InvalidCall,
    /// Wine returns `E_FAIL` when the data does not parse as DXBC.
    InvalidDxbc,
    /// Wine returns `E_FAIL` when the selected chunk count is not the one the part requires.
    NoMatchingParts,
}

impl BlobPartError {
    /// The HRESULT that Wine returns for this failure.
    pub const fn hresult(self) -> u32 {
        match self {
            Self::InvalidCall => D3DERR_INVALIDCALL,
            Self::InvalidDxbc | Self::NoMatchingParts => E_FAIL,
        }
    }
}

impl std::fmt::Display for BlobPartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCall => f.write_str("invalid call arguments"),
            Self::InvalidDxbc => f.write_str("data is not a valid DXBC container"),
            Self::NoMatchingParts => f.write_str("no matching signature chunks"),
        }
    }
}

impl std::error::Error for BlobPartError {}

/// One DXBC chunk: its four-byte tag and its payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DxbcSection {
    pub tag: [u8; 4],
    pub data: Vec<u8>,
}

/// The chunks selected for a signature part, in container order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureSections {
    pub sections: Vec<DxbcSection>,
}

/// Selects the signature chunks of a DXBC container as `D3DGetBlobPart` does.
///
/// `flags` must be zero, as it is for the `D3DGet*SignatureBlob` wrappers. Wine accepts
/// `OSG5` as an output signature in addition to `OSGN`, and the combined part accepts
/// `ISGN`, `OSGN`, and `OSG5`.
///
/// # Errors
///
/// - [`BlobPartError::InvalidCall`] if `data` is shorter than the DXBC header or `flags` is
///   non-zero.
/// - [`BlobPartError::InvalidDxbc`] if the header, chunk table, or a chunk range is malformed.
/// - [`BlobPartError::NoMatchingParts`] if the selected chunk count is not the count the
///   part requires.
pub fn get_signature_sections(
    data: &[u8],
    part: SignaturePart,
    flags: u32,
) -> Result<SignatureSections, BlobPartError> {
    if data.len() < DXBC_HEADER_SIZE || flags != 0 {
        return Err(BlobPartError::InvalidCall);
    }

    let selected: Vec<DxbcSection> = parse_dxbc_sections(data)?
        .into_iter()
        .filter(|section| includes(part, &section.tag))
        .collect();

    let expected_count = match part {
        SignaturePart::Input | SignaturePart::Output => 1,
        SignaturePart::InputAndOutput => 2,
    };
    if selected.len() != expected_count {
        return Err(BlobPartError::NoMatchingParts);
    }

    Ok(SignatureSections { sections: selected })
}

fn includes(part: SignaturePart, tag: &[u8; 4]) -> bool {
    let is_input = tag == b"ISGN";
    let is_output = tag == b"OSGN" || tag == b"OSG5";
    match part {
        SignaturePart::Input => is_input,
        SignaturePart::Output => is_output,
        SignaturePart::InputAndOutput => is_input || is_output,
    }
}

fn parse_dxbc_sections(data: &[u8]) -> Result<Vec<DxbcSection>, BlobPartError> {
    if data.get(..DXBC_MAGIC.len()) != Some(DXBC_MAGIC.as_slice()) {
        return Err(BlobPartError::InvalidDxbc);
    }

    let total_size = read_u32(data, TOTAL_SIZE_OFFSET)?;
    let section_count = read_u32(data, CHUNK_COUNT_OFFSET)?;
    let table_end = section_count
        .checked_mul(CHUNK_OFFSET_SIZE)
        .and_then(|table| table.checked_add(DXBC_HEADER_SIZE))
        .ok_or(BlobPartError::InvalidDxbc)?;
    if total_size < table_end || total_size > data.len() {
        return Err(BlobPartError::InvalidDxbc);
    }

    (0..section_count)
        .map(|index| read_chunk(data, total_size, index))
        .collect()
}

fn read_chunk(data: &[u8], total_size: usize, index: usize) -> Result<DxbcSection, BlobPartError> {
    let slot = DXBC_HEADER_SIZE + index * CHUNK_OFFSET_SIZE;
    let offset = read_u32(data, slot)?;
    let header_end = offset
        .checked_add(CHUNK_HEADER_SIZE)
        .ok_or(BlobPartError::InvalidDxbc)?;
    if header_end > total_size {
        return Err(BlobPartError::InvalidDxbc);
    }

    let tag: [u8; 4] = data[offset..offset + 4]
        .try_into()
        .map_err(|_| BlobPartError::InvalidDxbc)?;
    let chunk_size = read_u32(data, offset + 4)?;
    let chunk_end = header_end
        .checked_add(chunk_size)
        .ok_or(BlobPartError::InvalidDxbc)?;
    if chunk_end > total_size {
        return Err(BlobPartError::InvalidDxbc);
    }

    Ok(DxbcSection {
        tag,
        data: data[header_end..chunk_end].to_vec(),
    })
}

/// Reads a little-endian `u32` at `offset` and returns it as `usize`.
fn read_u32(data: &[u8], offset: usize) -> Result<usize, BlobPartError> {
    let end = offset.checked_add(4).ok_or(BlobPartError::InvalidDxbc)?;
    let bytes: [u8; 4] = data
        .get(offset..end)
        .ok_or(BlobPartError::InvalidDxbc)?
        .try_into()
        .map_err(|_| BlobPartError::InvalidDxbc)?;
    usize::try_from(u32::from_le_bytes(bytes)).map_err(|_| BlobPartError::InvalidDxbc)
}
