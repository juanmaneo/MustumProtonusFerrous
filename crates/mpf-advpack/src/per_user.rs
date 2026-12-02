//! Active Setup operations from Wine's `advpack.c` (not native Windows rollback).

use crate::{wide_prefix, AdvpackError};

pub const ACTIVE_SETUP_KEY: &str = r"SOFTWARE\Microsoft\Active Setup\Installed Components";

/// UTF-16 fields of PERUSERSECTIONW, without C's fixed-size array limits.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PerUserSection {
    pub guid: Vec<u16>,
    pub display_name: Vec<u16>,
    pub locale: Vec<u16>,
    pub stub: Vec<u16>,
    pub version: Vec<u16>,
    pub component_id: Vec<u16>,
    pub is_installed: u32,
    /// Wine does not implement rollback; this field is deliberately ignored.
    pub rollback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryValue {
    /// REG_SZ payload without its terminator. Backends must append a UTF-16 NUL.
    String(Vec<u16>),
    Dword(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerUserWrite {
    /// None denotes the default unnamed value.
    pub name: Option<&'static str>,
    pub value: RegistryValue,
}

/// Injectable registry operations. Implementations own their handles and must
/// release them on every exit. Setup is HKLM/ACTIVE_SETUP_KEY with KEY_WRITE;
/// the component is its GUID subkey with KEY_ALL_ACCESS.
pub trait PerUserStore {
    fn create_setup_key(&mut self) -> Result<(), AdvpackError>;
    fn create_component_key(&mut self, guid: &[u16]) -> Result<(), AdvpackError>;
    fn set_value(&mut self, write: &PerUserWrite) -> Result<(), AdvpackError>;
}

/// SetPerUserSecValuesW: null/empty GUID succeeds without touching the registry;
/// key creation failures fail, individual value-write failures do not. Unlike W,
/// Wine's ANSI wrapper rejects a null struct; no ANSI conversion is provided here.
pub fn set_per_user_values(
    section: Option<&PerUserSection>,
    store: &mut impl PerUserStore,
) -> Result<(), AdvpackError> {
    let Some(section) = section else {
        return Ok(());
    };
    let guid = wide_prefix(&section.guid);
    if guid.is_empty() {
        return Ok(());
    }
    store.create_setup_key().map_err(|_| AdvpackError::Failed)?;
    store
        .create_component_key(guid)
        .map_err(|_| AdvpackError::Failed)?;
    for (name, value) in [
        (Some("StubPath"), &section.stub),
        (Some("Version"), &section.version),
        (Some("Locale"), &section.locale),
        (Some("ComponentID"), &section.component_id),
        (None, &section.display_name),
    ] {
        let value = wide_prefix(value);
        if !value.is_empty() {
            let _ = store.set_value(&PerUserWrite {
                name,
                value: RegistryValue::String(value.to_vec()),
            });
        }
    }
    let _ = store.set_value(&PerUserWrite {
        name: Some("IsInstalled"),
        value: RegistryValue::Dword(section.is_installed),
    });
    Ok(())
}

/// UserInstStubWrapperW's launch decision, given registry observations.
/// `real_stub` is a well-formed UTF-16 registry string (optional terminator), or
/// None for any query failure. Malformed/non-string registry bytes are outside
/// this helper's contract. The 260-WCHAR query buffer includes the terminator.
/// No environment expansion is done, even for REG_EXPAND_SZ. Ok(None) means S_OK
/// without launch; the caller must propagate launch_exe's result otherwise.
pub fn user_stub_command(
    parameters: Option<&[u16]>,
    setup_opened: bool,
    component_opened: bool,
    real_stub: Option<&[u16]>,
) -> Result<Option<Vec<u16>>, AdvpackError> {
    if parameters.map(wide_prefix).is_none_or(<[u16]>::is_empty) {
        return Err(AdvpackError::InvalidArgument);
    }
    if !setup_opened || !component_opened {
        return Err(AdvpackError::Failed);
    }
    let Some(stub) = real_stub else {
        return Ok(None);
    };
    let text = wide_prefix(stub);
    // Include a terminator when supplied as a Rust slice without one. Preserve
    // the raw value size when a terminator (and possibly padding) was supplied.
    let units = if stub.contains(&0) {
        stub.len()
    } else {
        stub.len().saturating_add(1)
    };
    if units > 260 || text.is_empty() {
        return Ok(None);
    }
    Ok(Some(text.to_vec()))
}
