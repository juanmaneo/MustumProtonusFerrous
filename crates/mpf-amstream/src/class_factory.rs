//! Selection logic from Wine `main.c`. This models the creation table, not COM activation.
use crate::{
    Guid, Hresult, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, CLSID_AMAUDIODATA,
    CLSID_AMAUDIOSTREAM, CLSID_AMDIRECTDRAWSTREAM, CLSID_AMMULTIMEDIASTREAM,
    CLSID_MEDIASTREAMFILTER, E_NOINTERFACE, IID_ICLASSFACTORY, IID_IUNKNOWN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComError {
    NoInterface,
    ClassNotAvailable,
    NoAggregation,
}

impl ComError {
    pub const fn hresult(self) -> Hresult {
        match self {
            Self::NoInterface => E_NOINTERFACE,
            Self::ClassNotAvailable => CLASS_E_CLASSNOTAVAILABLE,
            Self::NoAggregation => CLASS_E_NOAGGREGATION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    MultiMediaStream,
    DirectDrawStream,
    AudioStream,
    AudioData,
    MediaStreamFilter,
}

impl ObjectKind {
    pub const fn clsid(self) -> Guid {
        match self {
            Self::MultiMediaStream => CLSID_AMMULTIMEDIASTREAM,
            Self::DirectDrawStream => CLSID_AMDIRECTDRAWSTREAM,
            Self::AudioStream => CLSID_AMAUDIOSTREAM,
            Self::AudioData => CLSID_AMAUDIODATA,
            Self::MediaStreamFilter => CLSID_MEDIASTREAMFILTER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassFactory {
    kind: ObjectKind,
}

fn check_interface(iid: &Guid) -> Result<(), ComError> {
    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        Ok(())
    } else {
        Err(ComError::NoInterface)
    }
}

impl ClassFactory {
    pub fn kind(&self) -> ObjectKind {
        self.kind
    }

    pub fn query_interface(&self, iid: &Guid) -> Result<(), ComError> {
        check_interface(iid)
    }

    /// Returns the selected constructor after its aggregation check. Does not allocate an
    /// object or perform the instance's QueryInterface (which may still fail in Wine).
    pub fn creation_target(&self, outer: bool) -> Result<ObjectKind, ComError> {
        if outer {
            Err(ComError::NoAggregation)
        } else {
            Ok(self.kind)
        }
    }
}

/// Wine checks the requested factory interface before looking up the CLSID.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<ClassFactory, ComError> {
    check_interface(iid)?;
    for kind in [
        ObjectKind::MultiMediaStream,
        ObjectKind::DirectDrawStream,
        ObjectKind::AudioStream,
        ObjectKind::AudioData,
        ObjectKind::MediaStreamFilter,
    ] {
        if kind.clsid() == *clsid {
            return Ok(ClassFactory { kind });
        }
    }
    Err(ComError::ClassNotAvailable)
}
