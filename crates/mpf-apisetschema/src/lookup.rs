//! Portable namespace lookups from `dlls/ntdll/loader.c`.

use crate::Namespace;

/// Lookup failures, corresponding to Wine's invalid-parameter, apiset-not-present,
/// and DLL-not-found statuses, plus safe rejection of malformed section data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupError {
    InvalidName,
    NotPresent,
    TargetNotFound,
    Malformed,
}

/// Results of `ApiSetQueryApiSetPresenceEx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presence {
    pub in_schema: bool,
    pub present: bool,
}

impl Namespace<'_> {
    /// Resolve a counted UTF-16 contract name to a counted UTF-16 target DLL name.
    ///
    /// As in Wine, the last hyphen-delimited component and any extension do not
    /// participate in lookup. Value zero is the default; later values may override
    /// it for an exactly matching host. Slices need no terminating NUL; a host's
    /// end is treated as NUL. Case-insensitive comparisons currently cover ASCII,
    /// not Wine's full Unicode uppercase table.
    pub fn resolve(&self, name: &[u16], host: Option<&[u16]>) -> Result<Vec<u16>, LookupError> {
        self.target(self.find_entry(name)?, host)
    }

    /// `ApiSetQueryApiSetPresence`: accepts extensions and non-exact version names.
    /// Ordinary lookup failures become `false`; malformed data remains an error.
    pub fn is_present(&self, name: &[u16]) -> Result<bool, LookupError> {
        match self.resolve(name, None) {
            Ok(_) => Ok(true),
            Err(LookupError::Malformed) => Err(LookupError::Malformed),
            Err(_) => Ok(false),
        }
    }

    /// `ApiSetQueryApiSetPresenceEx`: rejects dots and requires an exact name
    /// (case-insensitive), including the last version component.
    pub fn presence(&self, name: &[u16]) -> Result<Presence, LookupError> {
        if name.contains(&u16::from(b'.')) {
            return Err(LookupError::InvalidName);
        }
        let entry = match self.find_entry(name) {
            Ok(entry) => entry,
            Err(LookupError::NotPresent) => {
                return Ok(Presence {
                    in_schema: false,
                    present: false,
                });
            }
            Err(error) => return Err(error),
        };
        let length = self.entry_field(entry, 8)? as usize;
        let in_schema = name.len().checked_mul(2) == Some(length)
            && wcsnieq(
                &self.units(self.entry_field(entry, 4)?, name.len())?,
                name,
                name.len(),
            );
        let present = if in_schema {
            match self.target(entry, None) {
                Ok(_) => true,
                Err(LookupError::TargetNotFound) => false,
                Err(error) => return Err(error),
            }
        } else {
            false
        };
        Ok(Presence { in_schema, present })
    }

    fn find_entry(&self, name: &[u16]) -> Result<u32, LookupError> {
        if name.len() <= 4
            || (!wcsnieq(name, &[97, 112, 105, 45], 4) && !wcsnieq(name, &[101, 120, 116, 45], 4))
        {
            return Err(LookupError::InvalidName);
        }
        let mut hash_len = 0;
        for (i, &unit) in name.iter().enumerate() {
            if unit == u16::from(b'.') {
                break;
            }
            if unit == u16::from(b'-') {
                hash_len = i;
            }
        }
        let hash = name.iter().take(hash_len).fold(0u32, |hash, &unit| {
            let lower = if (65..=90).contains(&unit) {
                unit + 32
            } else {
                unit
            };
            hash.wrapping_mul(self.factor)
                .wrapping_add(u32::from(lower))
        });

        // Wine uses an inclusive binary search. Preserve its probe order even
        // for sections containing duplicate hashes.
        let mut min = 0i64;
        let mut max = i64::from(self.count) - 1;
        while min <= max {
            let pos = (min + max) / 2;
            let candidate = self.table_dword(self.hashes, pos as u32, 8, 0)?;
            if candidate < hash {
                min = pos + 1;
            } else if candidate > hash {
                max = pos - 1;
            } else {
                let entry = self.table_dword(self.hashes, pos as u32, 8, 4)?;
                if entry >= self.count {
                    return Err(LookupError::Malformed);
                }
                if hash_len.checked_mul(2) != Some(self.entry_field(entry, 12)? as usize) {
                    break;
                }
                let stored = self.units(self.entry_field(entry, 4)?, hash_len)?;
                if !wcsnieq(&stored, name, hash_len) {
                    break;
                }
                return Ok(entry);
            }
        }
        Err(LookupError::NotPresent)
    }

    fn target(&self, entry: u32, host: Option<&[u16]>) -> Result<Vec<u16>, LookupError> {
        let base = self.entry_field(entry, 16)?;
        let count = self.entry_field(entry, 20)?;
        if count == 0 {
            return Err(LookupError::TargetNotFound);
        }
        let mut selected = 0;
        if let Some(host) = host {
            for index in 1..count {
                let len = self.table_dword(base, index, 0x14, 8)? as usize / 2;
                let at = self.table_dword(base, index, 0x14, 4)?;
                let stored = self.units(at, len)?;
                if wcsnieq(host, &stored, len) && unit(host, len) == 0 {
                    selected = index;
                    break;
                }
            }
        }
        let at = self.table_dword(base, selected, 0x14, 12)?;
        if at == 0 {
            return Err(LookupError::TargetNotFound);
        }
        let length = self.table_dword(base, selected, 0x14, 16)?;
        // Wine stores the byte length in a USHORT UNICODE_STRING.Length.
        self.units(at, usize::from(length as u16) / 2)
    }

    fn entry_field(&self, entry: u32, field: usize) -> Result<u32, LookupError> {
        self.table_dword(self.entries, entry, 0x18, field)
    }
}

fn unit(s: &[u16], at: usize) -> u16 {
    s.get(at).map_or(0, |&unit| unit)
}

fn upper(unit: u16) -> u16 {
    if (97..=122).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

fn wcsnieq(a: &[u16], b: &[u16], count: usize) -> bool {
    for i in 0..count {
        let left = unit(a, i);
        if upper(left) != upper(unit(b, i)) {
            return false;
        }
        if left == 0 {
            return true;
        }
    }
    true
}
