//! The `checksum` of `fdi.c`, which covers a CFDATA block.

/// XORs the little-endian 32-bit words of `data` into `seed`, then XORs in the
/// trailing bytes that do not fill a word, packed big-endian.
pub fn checksum(data: &[u8], seed: u32) -> u32 {
    let (words, tail) = data.as_chunks::<4>();
    let csum = words
        .iter()
        .fold(seed, |acc, w| acc ^ u32::from_le_bytes(*w));
    let packed = tail.iter().fold(0, |acc, &b| (acc << 8) | u32::from(b));
    csum ^ packed
}

/// Checks a CFDATA checksum as `fdi.c` does while decoding a block.
///
/// The checksum covers the compressed payload followed by the four on-disk
/// bytes for compressed and uncompressed sizes. A stored checksum of zero means
/// that the block has no checksum and is accepted without calculation. The
/// payload is limited to the 16-bit byte count used by Wine's internal helper.
pub fn verify_cfdata_checksum(stored: u32, payload: &[u8], sizes: [u8; 4]) -> bool {
    if stored == 0 {
        return true;
    }

    let byte_count = usize::from(u16::MAX).min(payload.len());
    let calculated = checksum(&sizes, checksum(&payload[..byte_count], 0));
    calculated == stored
}
