//! Safe memory helpers from Wine `dlls/ntdll/string.c`.

/// Fills every byte in `destination` with `value`.
///
/// Matches Wine `RtlFillMemory` when the slice length represents its `Length`
/// argument. The slice bounds keep the operation within valid destination
/// storage.
pub fn rtl_fill_memory(destination: &mut [u8], value: u8) {
    destination.fill(value);
}
