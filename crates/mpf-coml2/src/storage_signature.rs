//! Compound-file signature detection corresponding to Wine's `StgIsStorageILockBytes`.

/// The 8-byte OLE2 compound-file signature.
pub const STORAGE_MAGIC: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

/// Checks the first eight bytes from an offset-zero read for the OLE2 compound-file signature.
///
/// Wine's `StgIsStorageILockBytes` returns `S_OK` only when all eight bytes were read and match;
/// a short read or any mismatch returns `S_FALSE`. Its underlying `ReadAt` HRESULT is ignored.
pub fn is_storage_lock_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(&STORAGE_MAGIC)
}
