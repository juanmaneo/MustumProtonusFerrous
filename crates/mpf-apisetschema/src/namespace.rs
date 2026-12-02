//! A bounded view of the version 6 namespace described by `include/winternl.h`.

use crate::LookupError;

/// Errors reading the namespace header, before attempting a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamespaceError {
    /// The input does not contain the version, size, or declared section bytes.
    Truncated,
    /// Wine's loader only accepts version 6.
    UnsupportedVersion(u32),
    /// The declared size cannot contain the seven-dword header.
    SizeTooSmall(u32),
}

/// A borrowed ApiSetSchema version 6 section, not a PE image.
///
/// Header validation follows the version/size checks in Wine's `load_apiset_dll`.
/// Unlike Wine's pointer-based reader, this view also requires a complete header
/// and bounds-checks every accessed table and string against the declared size.
/// Tables are checked lazily, when used by a lookup.
#[derive(Debug, Clone, Copy)]
pub struct Namespace<'a> {
    bytes: &'a [u8],
    pub(crate) count: u32,
    pub(crate) entries: u32,
    pub(crate) hashes: u32,
    pub(crate) factor: u32,
}

impl<'a> Namespace<'a> {
    /// Read the header of a `.apiset` section. Trailing section padding is ignored.
    pub fn parse(section: &'a [u8]) -> Result<Self, NamespaceError> {
        let version = dword(section, 0).ok_or(NamespaceError::Truncated)?;
        if version != 6 {
            return Err(NamespaceError::UnsupportedVersion(version));
        }
        let size = dword(section, 4).ok_or(NamespaceError::Truncated)?;
        if size < 0x1c {
            return Err(NamespaceError::SizeTooSmall(size));
        }
        let bytes = section
            .get(..size as usize)
            .ok_or(NamespaceError::Truncated)?;
        Ok(Self {
            bytes,
            count: dword(bytes, 12).ok_or(NamespaceError::Truncated)?,
            entries: dword(bytes, 16).ok_or(NamespaceError::Truncated)?,
            hashes: dword(bytes, 20).ok_or(NamespaceError::Truncated)?,
            factor: dword(bytes, 24).ok_or(NamespaceError::Truncated)?,
        })
    }

    pub(crate) fn table_dword(
        &self,
        base: u32,
        index: u32,
        stride: usize,
        field: usize,
    ) -> Result<u32, LookupError> {
        let at = (index as usize)
            .checked_mul(stride)
            .and_then(|offset| (base as usize).checked_add(offset))
            .and_then(|offset| offset.checked_add(field))
            .ok_or(LookupError::Malformed)?;
        dword(self.bytes, at).ok_or(LookupError::Malformed)
    }

    pub(crate) fn units(&self, at: u32, count: usize) -> Result<Vec<u16>, LookupError> {
        // A zero-length string makes no memory access, regardless of its offset.
        if count == 0 {
            return Ok(Vec::new());
        }
        let end = count
            .checked_mul(2)
            .and_then(|len| (at as usize).checked_add(len))
            .ok_or(LookupError::Malformed)?;
        let bytes = self
            .bytes
            .get(at as usize..end)
            .ok_or(LookupError::Malformed)?;
        Ok(bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect())
    }
}

fn dword(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let bytes = bytes.get(at..end)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}
