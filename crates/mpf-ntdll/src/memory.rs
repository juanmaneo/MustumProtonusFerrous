//! Safe memory helpers from Wine `dlls/ntdll/string.c`.

/// Fills every byte in `destination` with `value`.
///
/// Matches Wine `RtlFillMemory` when the slice length represents its `Length`
/// argument. The slice bounds keep the operation within valid destination
/// storage.
pub fn rtl_fill_memory(destination: &mut [u8], value: u8) {
    destination.fill(value);
}

/// Sets every byte in `destination` to zero.
///
/// Matches Wine `RtlZeroMemory` when the slice length represents its `Length`
/// argument. The slice bounds keep the operation within valid destination
/// storage.
pub fn rtl_zero_memory(destination: &mut [u8]) {
    destination.fill(0);
}

/// Returns the number of equal bytes at the start of two buffers.
///
/// Matches Wine `RtlCompareMemory` over the requested `length`. Returns `None`
/// if either safe slice is shorter than `length`; this prevents the out-of-bounds
/// reads that an invalid C pointer/length pair would cause.
#[must_use]
pub fn rtl_compare_memory(first: &[u8], second: &[u8], length: usize) -> Option<usize> {
    let first = first.get(..length)?;
    let second = second.get(..length)?;
    Some(
        first
            .iter()
            .zip(second)
            .take_while(|(first_byte, second_byte)| first_byte == second_byte)
            .count(),
    )
}

/// Returns the matching prefix length in bytes when comparing 32-bit words.
///
/// Matches Wine `RtlCompareMemoryUlong`: only complete words in `length` are
/// examined, and a trailing partial word is ignored. The byte slice is decoded
/// as little-endian, matching Windows `ULONG` storage. Returns `None` if the
/// slice does not contain all complete words that would be read.
#[must_use]
pub fn rtl_compare_memory_ulong(source: &[u8], length: usize, value: u32) -> Option<usize> {
    const ULONG_SIZE: usize = std::mem::size_of::<u32>();

    let compared_length = length / ULONG_SIZE * ULONG_SIZE;
    let compared_bytes = source.get(..compared_length)?;
    Some(
        compared_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .take_while(|word| u32::from_le_bytes(**word) == value)
            .count()
            * ULONG_SIZE,
    )
}
