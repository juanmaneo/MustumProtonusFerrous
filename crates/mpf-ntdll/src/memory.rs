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

/// Compares the requested prefixes of two byte slices in lexicographic order.
///
/// Matches Wine 11.22's `memcmp` behavior in `dlls/ntdll/string.c`: bytes are
/// compared as unsigned values, and the result indicates whether the first
/// differing byte is less than, equal to, or greater than its counterpart.
/// Returns `None` if either slice is shorter than `length`.
#[must_use]
pub fn rtl_compare_memory_ordered(
    first: &[u8],
    second: &[u8],
    length: usize,
) -> Option<std::cmp::Ordering> {
    let first = first.get(..length)?;
    let second = second.get(..length)?;
    Some(first.cmp(second))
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

/// Fills every complete 32-bit word in `destination` with `value`.
///
/// Matches Wine `RtlFillMemoryUlong`: the slice length is a byte count, only
/// complete words are written, and any trailing bytes remain unchanged. Words
/// are stored little-endian as on Windows.
pub fn rtl_fill_memory_ulong(destination: &mut [u8], value: u32) {
    let value_bytes = value.to_le_bytes();
    for word in destination.as_chunks_mut::<4>().0 {
        *word = value_bytes;
    }
}

/// Moves bytes within one backing buffer, including when the ranges overlap.
///
/// `destination_start` and `source_start` are byte offsets into `buffer`.
/// Returns `None` if a non-empty source or destination range overflows or lies
/// outside the buffer. A zero-length move is a no-op.
#[must_use]
pub fn rtl_move_memory(
    buffer: &mut [u8],
    destination_start: usize,
    source_start: usize,
    length: usize,
) -> Option<()> {
    if length == 0 {
        return Some(());
    }

    let source_end = source_start.checked_add(length)?;
    let destination_end = destination_start.checked_add(length)?;
    buffer.get(source_start..source_end)?;
    buffer.get(destination_start..destination_end)?;
    buffer.copy_within(source_start..source_end, destination_start);
    Some(())
}

/// Copies exactly `length` bytes from `source` to `destination`.
///
/// Matches Wine `RtlCopyMemory` for non-overlapping memory. Rust's distinct
/// shared and mutable borrows enforce that contract. Returns `None` if either
/// slice is shorter than `length`, without modifying the destination.
#[must_use]
pub fn rtl_copy_memory(destination: &mut [u8], source: &[u8], length: usize) -> Option<()> {
    let source_bytes = source.get(..length)?;
    let destination_bytes = destination.get_mut(..length)?;
    destination_bytes.copy_from_slice(source_bytes);
    Some(())
}

/// Copies bytes within one backing buffer using Wine 11.22's overlap behavior.
///
/// Wine 11.22's `RtlCopyMemory` calls Wine's `memcpy`, whose source explicitly
/// says it behaves like `memmove`. This models that implementation detail, not
/// the documented `RtlCopyMemory` contract, which requires non-overlapping
/// ranges. The offsets are byte offsets into `buffer`. Returns `None` if a
/// non-empty source or destination range overflows or lies outside the buffer.
/// A zero-length copy returns `Some(())` without checking either offset.
#[must_use]
pub fn rtl_copy_memory_within(
    buffer: &mut [u8],
    destination_start: usize,
    source_start: usize,
    length: usize,
) -> Option<()> {
    rtl_move_memory(buffer, destination_start, source_start, length)
}

/// Copies bytes using Wine's `RtlCopyMemoryNonTemporal` alias.
///
/// The Wine spec exposes this x86_64 export as an alias of `RtlCopyMemory`.
/// This safe model preserves that behavior and makes no cache-policy guarantee.
#[must_use]
pub fn rtl_copy_memory_non_temporal(
    destination: &mut [u8],
    source: &[u8],
    length: usize,
) -> Option<()> {
    rtl_copy_memory(destination, source, length)
}
