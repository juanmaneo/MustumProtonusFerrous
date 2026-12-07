//! DXBC containers: the header, the offset table and the chunks that `blob.c` reads and writes.

use crate::blob::{DXBC_HEADER_SIZE, TAG_DXBC};
pub use crate::checksum::dxbc_checksum;

/// One chunk of a DXBC container: its FourCC tag and its payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section<'a> {
    tag: u32,
    data: &'a [u8],
}

impl<'a> Section<'a> {
    /// A chunk with the FourCC `tag`, read as a little-endian `u32`, and payload `data`.
    pub fn new(tag: u32, data: &'a [u8]) -> Self {
        Self { tag, data }
    }

    /// The FourCC tag, as a little-endian `u32`.
    pub fn tag(&self) -> u32 {
        self.tag
    }

    /// The payload, without the 8-byte chunk header.
    pub fn data(&self) -> &'a [u8] {
        self.data
    }
}

/// Errors of [`parse_dxbc`] and [`serialize_dxbc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DxbcError {
    /// The container is shorter than its 32-byte header.
    #[error("DXBC container of {len} bytes is shorter than its 32-byte header")]
    TooSmall { len: usize },
    /// The first four bytes are not `DXBC`.
    #[error("DXBC magic is missing")]
    BadMagic,
    /// The checksum in bytes 4..20 does not match the container.
    #[error("DXBC checksum does not match the container")]
    ChecksumMismatch,
    /// The version word is not 1.
    #[error("DXBC version {0} is not 1")]
    UnsupportedVersion(u32),
    /// The offset table does not fit in the container.
    #[error("DXBC offset table of {count} entries does not fit in {len} bytes")]
    OffsetTableOutOfRange { count: u32, len: usize },
    /// A chunk header starts outside the container.
    #[error("DXBC chunk {index} starts at offset {offset}, outside the container")]
    ChunkOffsetOutOfRange { index: usize, offset: u32 },
    /// A chunk's payload runs past the end of the container.
    #[error("DXBC chunk {index} at offset {offset} with size {size} runs past the container")]
    ChunkSizeOutOfRange {
        index: usize,
        offset: u32,
        size: u32,
    },
    /// The container needs an offset or size that does not fit in 32 bits.
    #[error("DXBC container is too large for 32-bit offsets")]
    TooLarge,
}

/// Splits a DXBC container into its chunks. The checksum and the version are checked, and each
/// chunk's header and payload must lie inside the container. The total-size word at 24..28 is
/// not checked: vkd3d does not check it either, and the chunks alone define the container.
///
/// # Errors
///
/// Returns a [`DxbcError`] for a short, corrupt or out-of-range container.
pub fn parse_dxbc(data: &[u8]) -> Result<Vec<Section<'_>>, DxbcError> {
    let (Some(header), Some(hashed)) = (data.first_chunk::<DXBC_HEADER_SIZE>(), data.get(20..))
    else {
        return Err(DxbcError::TooSmall { len: data.len() });
    };
    if header[0..4] != TAG_DXBC.to_le_bytes() {
        return Err(DxbcError::BadMagic);
    }
    if header[4..20] != dxbc_checksum(hashed) {
        return Err(DxbcError::ChecksumMismatch);
    }
    let version = u32::from_le_bytes([header[20], header[21], header[22], header[23]]);
    if version != 1 {
        return Err(DxbcError::UnsupportedVersion(version));
    }

    let count = u32::from_le_bytes([header[28], header[29], header[30], header[31]]);
    // vkd3d reads the table without this check. A corrupt count would make it read past the
    // container, so an out-of-range table is an error here.
    let table = usize::try_from(count)
        .unwrap_or(usize::MAX)
        .checked_mul(4)
        .and_then(|bytes| bytes.checked_add(DXBC_HEADER_SIZE))
        .and_then(|end| data.get(DXBC_HEADER_SIZE..end))
        .ok_or(DxbcError::OffsetTableOutOfRange {
            count,
            len: data.len(),
        })?;

    table
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(index, entry)| parse_chunk(data, index, u32::from_le_bytes(*entry)))
        .collect()
}

fn parse_chunk(data: &[u8], index: usize, offset: u32) -> Result<Section<'_>, DxbcError> {
    let at = usize::try_from(offset).unwrap_or(usize::MAX);
    let Some((chunk_header, body)) = data.get(at..).and_then(<[u8]>::split_first_chunk::<8>) else {
        return Err(DxbcError::ChunkOffsetOutOfRange { index, offset });
    };
    let [t0, t1, t2, t3, s0, s1, s2, s3] = *chunk_header;
    let size = u32::from_le_bytes([s0, s1, s2, s3]);
    let Some(payload) = body.get(..usize::try_from(size).unwrap_or(usize::MAX)) else {
        return Err(DxbcError::ChunkSizeOutOfRange {
            index,
            offset,
            size,
        });
    };
    Ok(Section::new(u32::from_le_bytes([t0, t1, t2, t3]), payload))
}

/// Builds a DXBC container from `sections`, in order, with a valid checksum. Each chunk starts
/// on a 4-byte boundary; the padding bytes before it are `0xab`.
///
/// # Errors
///
/// Returns [`DxbcError::TooLarge`] when a chunk or the whole container needs an offset or size
/// that does not fit in 32 bits. The layout is computed before any payload is copied, so this
/// fails without writing the output.
pub fn serialize_dxbc(sections: &[Section<'_>]) -> Result<Vec<u8>, DxbcError> {
    // The layout is computed in absolute container offsets, with saturating arithmetic. An
    // overflowed value saturates to `usize::MAX`, which `to_u32` rejects on 64-bit targets.
    let mut layout = Vec::with_capacity(sections.len());
    let mut next = DXBC_HEADER_SIZE.saturating_add(sections.len().saturating_mul(4));
    for section in sections {
        let start = next.saturating_add(3) & !3;
        layout.push((to_u32(start)?, to_u32(section.data.len())?));
        next = start.saturating_add(8).saturating_add(section.data.len());
    }
    let total = to_u32(next)?;
    // Never saturates: a count above `u32::MAX` makes the first chunk's offset exceed
    // `u32::MAX`, which `to_u32` rejects above.
    let count = u32::try_from(sections.len()).unwrap_or(u32::MAX);

    // The body starts at offset 20, which is 4-aligned, so body offsets and absolute offsets
    // agree modulo 4 and the padding below lands the chunks where the layout says.
    let mut body = Vec::with_capacity(next - 20);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&total.to_le_bytes());
    body.extend_from_slice(&count.to_le_bytes());
    for (offset, _) in &layout {
        body.extend_from_slice(&offset.to_le_bytes());
    }
    for (section, (_, size)) in sections.iter().zip(&layout) {
        body.resize(body.len().next_multiple_of(4), 0xab);
        body.extend_from_slice(&section.tag.to_le_bytes());
        body.extend_from_slice(&size.to_le_bytes());
        body.extend_from_slice(section.data);
    }

    let mut out = Vec::with_capacity(20 + body.len());
    out.extend_from_slice(&TAG_DXBC.to_le_bytes());
    out.extend_from_slice(&dxbc_checksum(&body));
    out.extend_from_slice(&body);
    Ok(out)
}

fn to_u32(value: usize) -> Result<u32, DxbcError> {
    u32::try_from(value).map_err(|_| DxbcError::TooLarge)
}
