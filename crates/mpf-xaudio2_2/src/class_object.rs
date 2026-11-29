use crate::guid::{is_equal_guid, Guid};
use crate::hresult::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, S_OK};

pub const CLSID_XAUDIO2: Guid = Guid {
    data1: 0xb802_058a,
    data2: 0x464a,
    data3: 0x42db,
    data4: [0xbc, 0x10, 0xb6, 0x50, 0xd6, 0xf2, 0x58, 0x6a],
};
pub const CLSID_AUDIO_VOLUME_METER: Guid = Guid {
    data1: 0xf5ca_7b34,
    data2: 0x8055,
    data3: 0x42c0,
    data4: [0xb8, 0x36, 0x21, 0x61, 0x29, 0xeb, 0x7e, 0x30],
};
pub const CLSID_AUDIO_REVERB: Guid = Guid {
    data1: 0x629c_f0de,
    data2: 0x3ecc,
    data3: 0x41e7,
    data4: [0x99, 0x26, 0xf7, 0xe4, 0x3e, 0xeb, 0xec, 0x51],
};
pub const CLSID_FX_REVERB: Guid = Guid {
    data1: 0x7d9a_ca56,
    data2: 0xcb68,
    data3: 0x4807,
    data4: [0xb6, 0x32, 0xb1, 0x37, 0x35, 0x2e, 0x85, 0x96],
};

#[derive(PartialEq, Eq)]
pub enum XapoClass {
    VolumeMeter,
    Reverb,
}

#[derive(PartialEq, Eq)]
pub enum ClassObject {
    XAudio2,
    Xapo(XapoClass),
}

/// Port of `DllGetClassObject`. The `riid` argument is not checked: the C factory constructors
/// ignore it, so the port does not take it.
pub fn class_object(rclsid: &Guid) -> Result<ClassObject, u32> {
    if is_equal_guid(rclsid, &CLSID_XAUDIO2) {
        Ok(ClassObject::XAudio2)
    } else if is_equal_guid(rclsid, &CLSID_AUDIO_VOLUME_METER) {
        Ok(ClassObject::Xapo(XapoClass::VolumeMeter))
    } else if is_equal_guid(rclsid, &CLSID_AUDIO_REVERB) {
        Ok(ClassObject::Xapo(XapoClass::Reverb))
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// Port of the `pOuter` check shared by `XAudio2CF_CreateInstance` and `xapocf_CreateInstance`.
/// `has_outer` is true when `pOuter` is non-NULL.
pub fn aggregation_gate(has_outer: bool) -> Result<(), u32> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of the part of `XAudio2CF_CreateInstance` that runs before the engine is built.
pub fn xaudio2_create_instance_gate(has_outer: bool) -> Result<(), u32> {
    aggregation_gate(has_outer)
}

/// Port of the gate and class dispatch in `xapocf_CreateInstance` for these early XAUDIO2 versions.
/// `clsid` is the class the factory was created for; classes other than the two XAPOs are rejected.
pub fn xapo_create_instance_class(clsid: &Guid, has_outer: bool) -> Result<XapoClass, u32> {
    aggregation_gate(has_outer)?;
    if is_equal_guid(clsid, &CLSID_AUDIO_VOLUME_METER) {
        Ok(XapoClass::VolumeMeter)
    } else if is_equal_guid(clsid, &CLSID_AUDIO_REVERB) {
        Ok(XapoClass::Reverb)
    } else {
        Err(E_INVALIDARG)
    }
}

/// Port of the `FIXME` stub `XAudio2CF_LockServer`: the flag is ignored and `S_OK` returned.
pub fn xaudio2_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of the `FIXME` stub `xapocf_LockServer`: the flag is ignored and `S_OK` returned.
pub fn xapo_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}
