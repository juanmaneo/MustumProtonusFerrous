use crate::guid::{is_equal_guid, Guid};
use crate::hresult::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, S_OK};

pub const CLSID_XAUDIO2: Guid = Guid {
    data1: 0xfac2_3f48,
    data2: 0x31f5,
    data3: 0x45a8,
    data4: [0xb4, 0x9b, 0x52, 0x25, 0xd6, 0x14, 0x01, 0xaa],
};
pub const CLSID_AUDIO_VOLUME_METER: Guid = Guid {
    data1: 0xc0c5_6f46,
    data2: 0x29b1,
    data3: 0x44e9,
    data4: [0x99, 0x39, 0xa3, 0x2c, 0xe8, 0x68, 0x67, 0xe2],
};
pub const CLSID_AUDIO_REVERB: Guid = Guid {
    data1: 0x6f6e_a3a9,
    data2: 0x2cf5,
    data3: 0x41cf,
    data4: [0x91, 0xc1, 0x21, 0x70, 0xb1, 0x54, 0x00, 0x63],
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
