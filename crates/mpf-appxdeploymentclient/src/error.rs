//! The typed failures of the ported `main.c` and `package.c` logic, and the `HRESULT` each one maps to at the DLL boundary.

use std::fmt;

use crate::hresult::{
    CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_OUTOFMEMORY, HRESULT,
};

/// A failure of the ported logic. Each variant names the C path that produces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeploymentError {
    /// `CLASS_E_CLASSNOTAVAILABLE`: `DllGetClassObject`, or a class id other than `PackageManager`.
    ClassNotAvailable,
    /// `E_NOINTERFACE`: `QueryInterface` for an IID that the object does not implement.
    NoInterface,
    /// `E_OUTOFMEMORY`: `factory_ActivateInstance` when `calloc` fails.
    OutOfMemory,
    /// `E_INVALIDARG`: `package_manager_FindPackagesByNamePublisher` with a NULL `HSTRING`.
    InvalidArgument,
    /// `E_NOTIMPL`: the body of a stub method.
    NotImplemented,
}

impl DeploymentError {
    /// The `HRESULT` that the C body returns for this failure.
    pub const fn hresult(self) -> HRESULT {
        match self {
            Self::ClassNotAvailable => CLASS_E_CLASSNOTAVAILABLE,
            Self::NoInterface => E_NOINTERFACE,
            Self::OutOfMemory => E_OUTOFMEMORY,
            Self::InvalidArgument => E_INVALIDARG,
            Self::NotImplemented => E_NOTIMPL,
        }
    }
}

impl fmt::Display for DeploymentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::ClassNotAvailable => "class not available",
            Self::NoInterface => "interface not supported",
            Self::OutOfMemory => "out of memory",
            Self::InvalidArgument => "invalid argument",
            Self::NotImplemented => "not implemented",
        };
        f.write_str(message)
    }
}

impl std::error::Error for DeploymentError {}
