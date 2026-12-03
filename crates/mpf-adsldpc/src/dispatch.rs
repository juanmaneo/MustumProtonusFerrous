use crate::wine_spec_unimplemented_stub;
use crate::{find_export, Arch, StubException, MODULE_NAME};
use std::fmt;

/// Why an export could not be dispatched for a target architecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError<'a> {
    /// The name is not present in `adsldpc.spec`.
    UnknownExport { name: &'a str },
    /// The export exists, but the spec restricts it to another architecture.
    UnsupportedArchitecture {
        name: &'static str,
        required: Arch,
        requested: Arch,
    },
    /// The ordinal is not present in the architecture-filtered spec export table.
    UnknownOrdinal { ordinal: u16, requested: Arch },
}

impl fmt::Display for DispatchError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownExport { name } => write!(formatter, "unknown adsldpc export {name:?}"),
            Self::UnsupportedArchitecture {
                name,
                required,
                requested,
            } => write!(
                formatter,
                "adsldpc export {name:?} is only available on {required:?}, not {requested:?}"
            ),
            Self::UnknownOrdinal { ordinal, requested } => write!(
                formatter,
                "unknown adsldpc ordinal {ordinal} on {requested:?}"
            ),
        }
    }
}

impl std::error::Error for DispatchError<'_> {}

/// Models invoking an export from `adsldpc.dll` for `target_arch`.
///
/// The Wine spec marks every export as a stub, so a successful dispatch returns the exception
/// record raised by that stub. This does not execute the non-returning native Wine exception path.
pub fn dispatch_export(name: &str, target_arch: Arch) -> Result<StubException, DispatchError<'_>> {
    let export = find_export(name).ok_or(DispatchError::UnknownExport { name })?;

    if let Some(required) = export.arch {
        if required != target_arch {
            return Err(DispatchError::UnsupportedArchitecture {
                name: export.name,
                required,
                requested: target_arch,
            });
        }
    }

    Ok(wine_spec_unimplemented_stub(MODULE_NAME, export.name))
}

/// Models invoking an export by its implicit Wine ordinal for `target_arch`.
pub fn dispatch_ordinal(
    ordinal: u16,
    target_arch: Arch,
) -> Result<StubException, DispatchError<'static>> {
    let export = crate::find_export_by_ordinal(ordinal, target_arch).ok_or(
        DispatchError::UnknownOrdinal {
            ordinal,
            requested: target_arch,
        },
    )?;

    Ok(wine_spec_unimplemented_stub(MODULE_NAME, export.name))
}
