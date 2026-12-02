//! Portable class-object model of `DllGetClassObject` and the class factory in Wine's
//! `dlls/activeds/pathname.c`, with the `QueryInterface` tables of `pathname.c` and
//! `dnwithbinary.c`.
//!
//! COM activation, the registry and reference counting are not modeled. A [`ComObject`] is an
//! owned value, and the objects expose only the interfaces that the reference's `QueryInterface`
//! accepts.

use crate::dn_with_binary::DnWithBinary;
use crate::guid::{
    Guid, CLSID_DN_WITH_BINARY, CLSID_PATHNAME, IID_IADS_DN_WITH_BINARY, IID_IADS_PATHNAME,
    IID_ICLASS_FACTORY, IID_IDISPATCH, IID_IUNKNOWN,
};
use crate::{
    HResult, Pathname, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE, S_OK,
};

/// The failures of `DllGetClassObject`, `IClassFactory::CreateInstance` and `QueryInterface`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComError {
    /// `E_NOINTERFACE`: the factory or object does not implement the requested interface.
    NoInterface,
    /// `CLASS_E_NOAGGREGATION`: `CreateInstance` was given an outer `IUnknown`.
    NoAggregation,
    /// `CLASS_E_CLASSNOTAVAILABLE`: the CLSID is not a class that this DLL serves.
    ClassNotAvailable,
}

impl ComError {
    /// The `HRESULT` that the reference returns for this error.
    pub fn hresult(self) -> HResult {
        match self {
            Self::NoInterface => E_NOINTERFACE,
            Self::NoAggregation => CLASS_E_NOAGGREGATION,
            Self::ClassNotAvailable => CLASS_E_CLASSNOTAVAILABLE,
        }
    }
}

/// The classes in Wine's `class_info` table. `DNWithString` is not in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClassKind {
    Pathname,
    DnWithBinary,
}

/// The class factory for one of the DLL's classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassFactory {
    kind: ClassKind,
}

impl ClassFactory {
    /// `IUnknown::QueryInterface` on the factory: `IUnknown` and `IClassFactory` only.
    pub fn query_interface(&self, iid: &Guid) -> Result<(), ComError> {
        if *iid == IID_IUNKNOWN || *iid == IID_ICLASS_FACTORY {
            Ok(())
        } else {
            Err(ComError::NoInterface)
        }
    }

    /// `IClassFactory::LockServer`. Wine's implementation is a stub that always returns `S_OK`
    /// and does not count locks, so this does the same.
    pub fn lock_server(&self, _lock: bool) -> HResult {
        S_OK
    }

    /// `IClassFactory::CreateInstance`. An outer `IUnknown` is refused before anything is created.
    /// The new object must then support `iid`, or the call fails and no object is returned.
    pub fn create_instance(&self, outer: bool, iid: &Guid) -> Result<ComObject, ComError> {
        if outer {
            return Err(ComError::NoAggregation);
        }
        let object = match self.kind {
            ClassKind::Pathname => ComObject::Pathname(Pathname::default()),
            ClassKind::DnWithBinary => ComObject::DnWithBinary(DnWithBinary::default()),
        };
        object.query_interface(iid)?;
        Ok(object)
    }
}

/// An object created by one of the DLL's class factories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComObject {
    Pathname(Pathname),
    DnWithBinary(DnWithBinary),
}

impl ComObject {
    /// `QueryInterface`: `IUnknown`, `IDispatch`, and the object's own interface.
    pub fn query_interface(&self, iid: &Guid) -> Result<(), ComError> {
        let own = match self {
            Self::Pathname(_) => IID_IADS_PATHNAME,
            Self::DnWithBinary(_) => IID_IADS_DN_WITH_BINARY,
        };
        if *iid == IID_IUNKNOWN || *iid == IID_IDISPATCH || *iid == own {
            Ok(())
        } else {
            Err(ComError::NoInterface)
        }
    }
}

/// `DllGetClassObject`: the factory for `clsid`, provided that the factory supports `iid`.
pub fn get_class_object(clsid: &Guid, iid: &Guid) -> Result<ClassFactory, ComError> {
    let kind = match *clsid {
        CLSID_PATHNAME => ClassKind::Pathname,
        CLSID_DN_WITH_BINARY => ClassKind::DnWithBinary,
        _ => return Err(ComError::ClassNotAvailable),
    };
    let factory = ClassFactory { kind };
    factory.query_interface(iid)?;
    Ok(factory)
}
