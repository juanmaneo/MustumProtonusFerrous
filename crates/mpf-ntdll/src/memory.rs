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
