use crate::stub::wine_spec_unimplemented_stub;
use crate::{
    find_export, find_export_by_ordinal, find_export_for_arch, Arch, StubException, MODULE_NAME,
};
use std::fmt;

/// Why a requested export could not be dispatched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError<'a> {
    /// The name is not present in `wdscore.spec`.
    UnknownExport { name: &'a str },
    /// The ordinal is not present in `wdscore.spec`.
    UnknownOrdinal { ordinal: u16 },
    /// The export exists, but the spec restricts it to another architecture.
    UnsupportedArchitecture {
        name: &'static str,
        required: Arch,
        requested: Arch,
    },
}

impl fmt::Display for DispatchError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownExport { name } => write!(formatter, "unknown wdscore export {name:?}"),
            Self::UnknownOrdinal { ordinal } => {
                write!(formatter, "unknown wdscore export ordinal {ordinal}")
            }
            Self::UnsupportedArchitecture {
                name,
                required,
                requested,
            } => write!(
                formatter,
                "wdscore export {name:?} is only available on {required:?}, not {requested:?}"
            ),
        }
    }
}

impl std::error::Error for DispatchError<'_> {}

/// Models invoking a named `wdscore.dll` export on `target_arch`.
///
/// Every current spec entry is an unconditional stub, so successful dispatch returns the
/// noncontinuable Wine stub exception data. No native exception is raised by this Rust function.
pub fn dispatch_export(name: &str, target_arch: Arch) -> Result<StubException, DispatchError<'_>> {
    let export = find_export(name).ok_or(DispatchError::UnknownExport { name })?;
    let available = find_export_for_arch(name, target_arch);
    if available.is_none() {
        let required = export
            .arch
            .expect("an unavailable export has an architecture restriction");
        return Err(DispatchError::UnsupportedArchitecture {
            name: export.name,
            required,
            requested: target_arch,
        });
    }

    Ok(wine_spec_unimplemented_stub(MODULE_NAME, export.name))
}

/// Models invoking an ordinal-addressed `wdscore.dll` export on `target_arch`.
pub fn dispatch_export_by_ordinal(
    ordinal: u16,
    target_arch: Arch,
) -> Result<StubException, DispatchError<'static>> {
    let export =
        find_export_by_ordinal(ordinal).ok_or(DispatchError::UnknownOrdinal { ordinal })?;
    dispatch_export(export.name, target_arch).map_err(|error| match error {
        DispatchError::UnknownExport { .. } => unreachable!("the ordinal resolved to an export"),
        DispatchError::UnknownOrdinal { .. } => {
            unreachable!("dispatch by name cannot miss an ordinal")
        }
        DispatchError::UnsupportedArchitecture {
            name,
            required,
            requested,
        } => DispatchError::UnsupportedArchitecture {
            name,
            required,
            requested,
        },
    })
}

/// Returns the modeled stub exception for an exact named export, or `None` for an unknown name.
pub fn export_stub(name: &str) -> Option<StubException> {
    find_export(name).map(|export| wine_spec_unimplemented_stub(MODULE_NAME, export.name))
}

/// Returns the modeled stub exception for an exported ordinal, or `None` for an unknown ordinal.
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException> {
    find_export_by_ordinal(ordinal)
        .map(|export| wine_spec_unimplemented_stub(MODULE_NAME, export.name))
}
