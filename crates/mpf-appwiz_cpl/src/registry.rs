use crate::{c_str, REG_SZ};
use std::collections::BTreeMap;

/// `REG_DWORD`: the value type of `SystemComponent`, `WindowsInstaller`, and `NoModify` flags.
pub const REG_DWORD: u32 = 4;

/// A registry root that `ResetApplicationList` reads, in the order it opens them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegRoot {
    /// `HKEY_LOCAL_MACHINE` with the Uninstall path.
    LocalMachine,
    /// The same key opened with `KEY_WOW64_32KEY`. Wine reads it only in 64-bit builds.
    LocalMachineWow6432,
    /// `HKEY_CURRENT_USER` with the Uninstall path.
    CurrentUser,
}

/// The roots `ResetApplicationList` reads. `is_64bit` is the caller's `sizeof(void*) > sizeof(int)`.
pub fn uninstall_roots(is_64bit: bool) -> Vec<RegRoot> {
    let mut roots = vec![RegRoot::LocalMachine];
    if is_64bit {
        roots.push(RegRoot::LocalMachineWow6432);
    }
    roots.push(RegRoot::CurrentUser);
    roots
}

/// A registry value: its type and raw bytes, as `RegQueryValueExW` returns them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegValue {
    ty: u32,
    data: Vec<u8>,
}

impl RegValue {
    pub fn new(ty: u32, data: Vec<u8>) -> Self {
        Self { ty, data }
    }

    /// A `REG_SZ` value. The data is UTF-16LE with a terminating NUL, as the registry stores it.
    pub fn sz(text: &str) -> Self {
        let data = text
            .encode_utf16()
            .chain(Some(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        Self::new(REG_SZ, data)
    }

    pub fn dword(value: u32) -> Self {
        Self::new(REG_DWORD, value.to_le_bytes().to_vec())
    }

    /// The data read as WCHARs up to the first NUL. An odd trailing byte is dropped.
    pub(crate) fn units(&self) -> Vec<u16> {
        let units: Vec<u16> = self
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        c_str(&units).to_vec()
    }

    pub(crate) fn sz_units(&self) -> Option<Vec<u16>> {
        (self.ty == REG_SZ).then(|| self.units())
    }

    pub(crate) fn is_sz(&self) -> bool {
        self.ty == REG_SZ
    }

    pub(crate) fn data_len(&self) -> usize {
        self.data.len()
    }

    /// The value read as `REG_DWORD` into a 4-byte buffer. Only data of exactly four bytes has a
    /// defined `REG_DWORD` value. Other lengths return `None`, so callers treat them as absent.
    pub(crate) fn dword_value(&self) -> Option<u32> {
        let bytes: [u8; 4] = self.data.as_slice().try_into().ok()?;
        (self.ty == REG_DWORD).then(|| u32::from_le_bytes(bytes))
    }

    pub(crate) fn is_dword_one(&self) -> bool {
        self.dword_value() == Some(1)
    }

    /// Reads the value into a zeroed 4-byte buffer, as the `NoModify` query does. Data longer than
    /// four bytes gives `ERROR_MORE_DATA`, which is `None`.
    pub(crate) fn dword_buffer(&self) -> Option<[u8; 4]> {
        let mut buffer = [0; 4];
        buffer
            .get_mut(..self.data.len())?
            .copy_from_slice(&self.data);
        Some(buffer)
    }
}

/// The values of one registry key. Value names match ASCII case-insensitively. The empty name is
/// the default value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegKey {
    values: BTreeMap<Vec<u16>, RegValue>,
}

impl RegKey {
    /// Sets the value named `name`, replacing any value whose name matches it.
    pub fn with(mut self, name: &str, value: RegValue) -> Self {
        let name: Vec<u16> = name.encode_utf16().collect();
        self.values.insert(fold(&name), value);
        self
    }

    /// The value named by `name`. The name is read up to its first NUL.
    pub fn value(&self, name: &[u16]) -> Option<&RegValue> {
        self.values.get(&fold(name))
    }

    pub(crate) fn get(&self, name: &str) -> Option<&RegValue> {
        let name: Vec<u16> = name.encode_utf16().collect();
        self.value(&name)
    }
}

/// Lowercases ASCII letters only. Wine's registry folding for other characters is not modeled.
fn fold(name: &[u16]) -> Vec<u16> {
    c_str(name).iter().map(|&unit| fold_unit(unit)).collect()
}

fn fold_unit(unit: u16) -> u16 {
    match u8::try_from(unit) {
        Ok(byte) => u16::from(byte.to_ascii_lowercase()),
        Err(_) => unit,
    }
}
