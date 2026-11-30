use crate::{
    Guid, Hresult, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE, S_FALSE, S_OK,
};

pub const IID_UNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub const IID_CLASS_FACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

pub const CLASSID_DIRECT_MUSIC_CHORD_MAP: Guid = Guid {
    data1: 0xd2ac_288f,
    data2: 0xb39b,
    data3: 0x11d1,
    data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};
pub const CLASSID_DIRECT_MUSIC_COMPOSER: Guid = Guid {
    data1: 0xd2ac_2890,
    data2: 0xb39b,
    data3: 0x11d1,
    data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};
pub const CLASSID_DIRECT_MUSIC_CHORD_MAP_TRACK: Guid = Guid {
    data1: 0xd2ac_2896,
    data2: 0xb39b,
    data3: 0x11d1,
    data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};
pub const CLASSID_DIRECT_MUSIC_TEMPLATE: Guid = Guid {
    data1: 0xd30b_cc65,
    data2: 0x60e8,
    data3: 0x11d1,
    data4: [0xa7, 0xce, 0, 0xa0, 0xc9, 0x13, 0xf7, 0x3c],
};
pub const CLASSID_DIRECT_MUSIC_SIGNPOST_TRACK: Guid = Guid {
    data1: 0xf17e_8672,
    data2: 0xc3b4,
    data3: 0x11d1,
    data4: [0x87, 0x0b, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};

/// Component factory selected by `DllGetClassObject`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    ChordMap,
    Composer,
    ChordMapTrack,
    Template,
    SignPostTrack,
}

/// A coarse, pointer-free representation of the interfaces exposed by these objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComInterface {
    Unknown,
    ClassFactory,
    Composer,
    ChordMap,
    DirectMusicObject,
    PersistStream,
    DirectMusicTrack,
    DirectMusicTrack8,
}

/// The Wine `DllGetClassObject` dispatch: only the five listed CLSIDs paired with
/// `IID_IClassFactory` succeed. Other combinations return `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    if *iid != IID_CLASS_FACTORY {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    let factory = if *clsid == CLASSID_DIRECT_MUSIC_CHORD_MAP {
        Factory::ChordMap
    } else if *clsid == CLASSID_DIRECT_MUSIC_COMPOSER {
        Factory::Composer
    } else if *clsid == CLASSID_DIRECT_MUSIC_CHORD_MAP_TRACK {
        Factory::ChordMapTrack
    } else if *clsid == CLASSID_DIRECT_MUSIC_TEMPLATE {
        Factory::Template
    } else if *clsid == CLASSID_DIRECT_MUSIC_SIGNPOST_TRACK {
        Factory::SignPostTrack
    } else {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    };
    Ok(factory)
}

/// `IClassFactory::QueryInterface` accepts only `IUnknown` and `IClassFactory`.
pub fn class_factory_query_interface(iid: &Guid) -> Hresult {
    if *iid == IID_UNKNOWN || *iid == IID_CLASS_FACTORY {
        S_OK
    } else {
        E_NOINTERFACE
    }
}

/// Models `IClassFactory::CreateInstance` and each creator's initial `QueryInterface`.
/// Aggregation is rejected before the component creator is called. The template creator is a
/// Wine stub that always returns `CLASS_E_CLASSNOTAVAILABLE`.
pub fn create_instance(
    factory: Factory,
    aggregated: bool,
    requested: ComInterface,
) -> Result<ComInterface, Hresult> {
    if aggregated {
        return Err(CLASS_E_NOAGGREGATION);
    }
    let supported = match factory {
        Factory::ChordMap => matches!(
            requested,
            ComInterface::Unknown
                | ComInterface::ChordMap
                | ComInterface::DirectMusicObject
                | ComInterface::PersistStream
        ),
        Factory::Composer => matches!(requested, ComInterface::Unknown | ComInterface::Composer),
        Factory::ChordMapTrack | Factory::SignPostTrack => matches!(
            requested,
            ComInterface::Unknown
                | ComInterface::DirectMusicTrack
                | ComInterface::DirectMusicTrack8
                | ComInterface::PersistStream
        ),
        Factory::Template => return Err(CLASS_E_CLASSNOTAVAILABLE),
    };
    if supported {
        Ok(requested)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// `DllCanUnloadNow` is supplied by `winecrt0` and reports the module as still in use.
pub const fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// The IDL-generated registration entry point reports success.
pub const fn dll_register_server() -> Hresult {
    S_OK
}

/// The IDL-generated unregistration entry point reports success.
pub const fn dll_unregister_server() -> Hresult {
    S_OK
}
