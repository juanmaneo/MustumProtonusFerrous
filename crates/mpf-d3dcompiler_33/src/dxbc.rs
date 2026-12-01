//! Safe DXBC section parsing for the signature-blob exports.
//!
//! Wine's `D3DGetInputSignatureBlob`, `D3DGetOutputSignatureBlob`, and
//! `D3DGetInputAndOutputSignatureBlob` select signature chunks from a DXBC
//! container, requiring exactly one matching input/output chunk (or one of
//! each for the combined part). This module models that selection result as
//! borrowed section data; it does not implement Wine's ID3DBlob interface or
//! DXBC re-serialization.

const DXBC_HEADER_SIZE: usize = 32;
const DXBC_MAGIC: &[u8; 4] = b"DXBC";
const TAG_INPUT_SIGNATURE: &[u8; 4] = b"ISGN";
const TAG_OUTPUT_SIGNATURE: &[u8; 4] = b"OSGN";
const TAG_OUTPUT_SIGNATURE_5: &[u8; 4] = b"OSG5";

/// Which signature sections to select, corresponding to the three
/// `d3dcompiler_33.spec` exports that wrap `d3dcompiler_get_blob_part`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignaturePart {
    Input,
    Output,
    InputAndOutput,
}

/// Failure category used by Wine's blob-part implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobPartError {
    /// The buffer is shorter than the DXBC header.
    InvalidCall,
    /// The container is malformed or does not contain the required sections.
    Failure,
}

/// One selected DXBC section. `data` contains the section payload, excluding
/// its four-byte tag and four-byte size prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignatureSection<'a> {
    pub tag: [u8; 4],
    pub data: &'a [u8],
}

/// Parse a DXBC container and select signature sections using Wine's
/// `check_blob_part` and `d3dcompiler_get_blob_part` rules.
///
/// Output signatures include either `OSGN` or `OSG5`. The selected section
/// count must be exactly one for an individual signature, or exactly two for
/// the combined input/output part; otherwise Wine returns `E_FAIL`.
pub fn get_signature_sections<'a>(
    data: &'a [u8],
    part: SignaturePart,
) -> Result<Vec<SignatureSection<'a>>, BlobPartError> {
    if data.len() < DXBC_HEADER_SIZE {
        return Err(BlobPartError::InvalidCall);
    }

    let sections = parse_dxbc_sections(data).ok_or(BlobPartError::Failure)?;
    let mut selected = Vec::new();

    for section in sections {
        let matches = match part {
            SignaturePart::Input => section.tag == *TAG_INPUT_SIGNATURE,
            SignaturePart::Output => {
                section.tag == *TAG_OUTPUT_SIGNATURE || section.tag == *TAG_OUTPUT_SIGNATURE_5
            }
            SignaturePart::InputAndOutput => {
                section.tag == *TAG_INPUT_SIGNATURE
                    || section.tag == *TAG_OUTPUT_SIGNATURE
                    || section.tag == *TAG_OUTPUT_SIGNATURE_5
            }
        };
        if matches {
            selected.push(section);
        }
    }

    let expected_count = match part {
        SignaturePart::Input | SignaturePart::Output => 1,
        SignaturePart::InputAndOutput => 2,
    };
    if selected.len() != expected_count {
        return Err(BlobPartError::Failure);
    }

    Ok(selected)
}

fn parse_dxbc_sections(data: &[u8]) -> Option<Vec<SignatureSection<'_>>> {
    if data.get(..4)? != DXBC_MAGIC {
        return None;
    }

    let total_size = read_u32(data, 24)? as usize;
    let section_count = read_u32(data, 28)? as usize;
    if total_size < DXBC_HEADER_SIZE || total_size > data.len() {
        return None;
    }

    let offsets_size = section_count.checked_mul(4)?;
    let table_end = DXBC_HEADER_SIZE.checked_add(offsets_size)?;
    if table_end > total_size {
        return None;
    }

    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset_position = DXBC_HEADER_SIZE.checked_add(index.checked_mul(4)?)?;
        let offset = read_u32(data, offset_position)? as usize;
        let section_header_end = offset.checked_add(8)?;
        if offset < table_end || section_header_end > total_size {
            return None;
        }

        let tag: [u8; 4] = data.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
        let payload_size = read_u32(data, offset.checked_add(4)?)? as usize;
        let payload_start = section_header_end;
        let payload_end = payload_start.checked_add(payload_size)?;
        if payload_end > total_size {
            return None;
        }

        sections.push(SignatureSection {
            tag,
            data: data.get(payload_start..payload_end)?,
        });
    }

    Some(sections)
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}
