use crate::wine_spec_unimplemented_stub;
use crate::{find_export, Arch, StubException};
use std::fmt;

const ADSLDPC_DLL_NAME: &str = "adsldpc.dll";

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

    Ok(wine_spec_unimplemented_stub(ADSLDPC_DLL_NAME, export.name))
}
