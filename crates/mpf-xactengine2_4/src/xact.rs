pub const XACT3_VER: u32 = 0x0204;
pub const XACTNOTIFICATIONTYPE_MAX: usize = 19;
pub const LAST_XACT_NOTIFICATION_TYPE: u8 = 15;
pub const LAST_FACT_NOTIFICATION_TYPE: u8 = 18;
pub const SUPPORTS_WAVE_APIS: bool = false;

/// `NOTIFY_SoundBank`: the notification carries a sound bank.
pub const NOTIFY_SOUND_BANK: u32 = 0x01;
/// `NOTIFY_WaveBank`: the notification carries a wave bank.
pub const NOTIFY_WAVE_BANK: u32 = 0x02;
/// `NOTIFY_Cue`: the notification carries a cue instance.
pub const NOTIFY_CUE: u32 = 0x04;
/// `NOTIFY_Wave`: the notification carries a wave instance.
pub const NOTIFY_WAVE: u32 = 0x08;
/// `NOTIFY_cueIndex`: the notification carries a cue index.
pub const NOTIFY_CUE_INDEX: u32 = 0x10;
/// `NOTIFY_waveIndex`: the notification carries a wave index.
pub const NOTIFY_WAVE_INDEX: u32 = 0x20;

pub const XACT_NOTIFICATION_CUE_PREPARED: u8 = 1;
pub const XACT_NOTIFICATION_CUE_PLAY: u8 = 2;
pub const XACT_NOTIFICATION_CUE_STOP: u8 = 3;
pub const XACT_NOTIFICATION_CUE_DESTROYED: u8 = 4;
pub const XACT_NOTIFICATION_MARKER: u8 = 5;
pub const XACT_NOTIFICATION_SOUND_BANK_DESTROYED: u8 = 6;
pub const XACT_NOTIFICATION_WAVE_BANK_DESTROYED: u8 = 7;
pub const XACT_NOTIFICATION_LOCAL_VARIABLE_CHANGED: u8 = 8;
pub const XACT_NOTIFICATION_GLOBAL_VARIABLE_CHANGED: u8 = 9;
pub const XACT_NOTIFICATION_GUI_CONNECTED: u8 = 10;
pub const XACT_NOTIFICATION_GUI_DISCONNECTED: u8 = 11;
pub const XACT_NOTIFICATION_WAVE_PLAY: u8 = 12;
pub const XACT_NOTIFICATION_WAVE_STOP: u8 = 13;
pub const XACT_NOTIFICATION_WAVE_BANK_PREPARED: u8 = 14;
pub const XACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT: u8 = 15;

pub const FACT_NOTIFICATION_CUE_PREPARED: u8 = 1;
pub const FACT_NOTIFICATION_CUE_PLAY: u8 = 2;
pub const FACT_NOTIFICATION_CUE_STOP: u8 = 3;
pub const FACT_NOTIFICATION_CUE_DESTROYED: u8 = 4;
pub const FACT_NOTIFICATION_MARKER: u8 = 5;
pub const FACT_NOTIFICATION_SOUND_BANK_DESTROYED: u8 = 6;
pub const FACT_NOTIFICATION_WAVE_BANK_DESTROYED: u8 = 7;
pub const FACT_NOTIFICATION_LOCAL_VARIABLE_CHANGED: u8 = 8;
pub const FACT_NOTIFICATION_GLOBAL_VARIABLE_CHANGED: u8 = 9;
pub const FACT_NOTIFICATION_GUI_CONNECTED: u8 = 10;
pub const FACT_NOTIFICATION_GUI_DISCONNECTED: u8 = 11;
pub const FACT_NOTIFICATION_WAVE_PREPARED: u8 = 12;
pub const FACT_NOTIFICATION_WAVE_PLAY: u8 = 13;
pub const FACT_NOTIFICATION_WAVE_STOP: u8 = 14;
pub const FACT_NOTIFICATION_WAVE_LOOPED: u8 = 15;
pub const FACT_NOTIFICATION_WAVE_DESTROYED: u8 = 16;
pub const FACT_NOTIFICATION_WAVE_BANK_PREPARED: u8 = 17;
pub const FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT: u8 = 18;

/// A COM GUID with the Windows field layout.
#[derive(PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// Port of `IsEqualGUID`: all sixteen bytes must match.
pub fn is_equal_guid(a: &Guid, b: &Guid) -> bool {
    a == b
}

pub const CLSID_XACTENGINE: Guid = Guid {
    data1: 0xbc3e_0fc6,
    data2: 0x2e0d,
    data3: 0x4c45,
    data4: [0xbc, 0x61, 0xd9, 0xc3, 0x28, 0x31, 0x9b, 0xd8],
};
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_IXACTENGINE: Guid = Guid {
    data1: 0x43a0_d4a8,
    data2: 0x9387,
    data3: 0x4e06,
    data4: [0x94, 0x33, 0x65, 0x41, 0x8f, 0xe7, 0x0a, 0x67],
};

pub const S_OK: u32 = 0;
pub const E_NOTIMPL: u32 = 0x8000_4001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_FAIL: u32 = 0x8000_4005;
pub const E_INVALIDARG: u32 = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: u32 = 0x8004_0111;

/// Port of the `FAILED` macro: a negative HRESULT.
pub fn failed(hr: u32) -> bool {
    (hr as i32) < 0
}

/// `xact_notification_type_from_fact`: maps a FACT notification number to the XACT2 (`0x0204`) one.
///
/// For `XACT3_VER < 0x0205`, wave-prepare/loop/destroy events are absent and wave/wavebank
/// notification numbers shift accordingly. Unmapped numbers return `0`.
pub fn xact_notification_type_from_fact(ty: u8) -> u8 {
    match ty {
        FACT_NOTIFICATION_CUE_PREPARED..=FACT_NOTIFICATION_GUI_DISCONNECTED => ty,
        FACT_NOTIFICATION_WAVE_PLAY => XACT_NOTIFICATION_WAVE_PLAY,
        FACT_NOTIFICATION_WAVE_STOP => XACT_NOTIFICATION_WAVE_STOP,
        FACT_NOTIFICATION_WAVE_BANK_PREPARED => XACT_NOTIFICATION_WAVE_BANK_PREPARED,
        FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT => {
            XACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT
        }
        _ => 0,
    }
}

/// `fact_notification_type_from_xact`: maps an XACT2 (`0x0204`) notification number to the FACT one.
///
/// Unmapped numbers outside `1..=15` return `0`.
pub fn fact_notification_type_from_xact(ty: u8) -> u8 {
    match ty {
        XACT_NOTIFICATION_CUE_PREPARED..=XACT_NOTIFICATION_GUI_DISCONNECTED => ty,
        XACT_NOTIFICATION_WAVE_PLAY => FACT_NOTIFICATION_WAVE_PLAY,
        XACT_NOTIFICATION_WAVE_STOP => FACT_NOTIFICATION_WAVE_STOP,
        XACT_NOTIFICATION_WAVE_BANK_PREPARED => FACT_NOTIFICATION_WAVE_BANK_PREPARED,
        XACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT => {
            FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT
        }
        _ => 0,
    }
}

/// The `flags` chain in `unwrap_notificationdesc`, keyed on the FACT notification number.
pub fn notify_flags(fact_type: u8) -> u32 {
    match fact_type {
        FACT_NOTIFICATION_CUE_PREPARED
        | FACT_NOTIFICATION_CUE_PLAY
        | FACT_NOTIFICATION_CUE_STOP
        | FACT_NOTIFICATION_CUE_DESTROYED
        | FACT_NOTIFICATION_MARKER
        | FACT_NOTIFICATION_LOCAL_VARIABLE_CHANGED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE
        }
        FACT_NOTIFICATION_WAVE_BANK_DESTROYED
        | FACT_NOTIFICATION_WAVE_BANK_PREPARED
        | FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT => NOTIFY_WAVE_BANK,
        FACT_NOTIFICATION_SOUND_BANK_DESTROYED => NOTIFY_SOUND_BANK,
        FACT_NOTIFICATION_WAVE_PLAY
        | FACT_NOTIFICATION_WAVE_STOP
        | FACT_NOTIFICATION_WAVE_LOOPED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
        }
        FACT_NOTIFICATION_WAVE_PREPARED | FACT_NOTIFICATION_WAVE_DESTROYED => {
            NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE
        }
        _ => 0,
    }
}

/// Fields actually copied by `unwrap_notificationdesc` for `XACT3_VER < 0x0205`:
/// `waveIndex` (`NOTIFY_WAVE_INDEX`) and `pWave` (`NOTIFY_WAVE`) are guarded by `#if XACT3_VER >= 0x0205`.
pub fn copied_notify_flags(fact_type: u8) -> u32 {
    notify_flags(fact_type) & !(NOTIFY_WAVE_INDEX | NOTIFY_WAVE)
}

/// Range validation and mapping from `IXACTEngine_RegisterNotification`.
pub fn register_notification_gate(xact_type: u8) -> Result<u8, u32> {
    if !(XACT_NOTIFICATION_CUE_PREPARED..=LAST_XACT_NOTIFICATION_TYPE).contains(&xact_type) {
        return Err(E_INVALIDARG);
    }
    Ok(fact_notification_type_from_xact(xact_type))
}

/// Range validation and mapping from `IXACTEngine_UnRegisterNotification`.
///
/// Out-of-range types return `None` (`S_OK` without calling FACT).
pub fn unregister_notification_gate(xact_type: u8) -> Option<u8> {
    if !(XACT_NOTIFICATION_CUE_PREPARED..=LAST_XACT_NOTIFICATION_TYPE).contains(&xact_type) {
        return None;
    }
    Some(fact_notification_type_from_xact(xact_type))
}

/// Port of `XACT3CF_QueryInterface`: serves `IUnknown` and `IClassFactory`.
pub fn class_factory_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_ICLASSFACTORY) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Port of `DllGetClassObject`.
pub fn dll_get_class_object(rclsid: &Guid, riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(rclsid, &CLSID_XACTENGINE) {
        class_factory_query_interface(riid)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// Port of `XACT3CF_AddRef`.
pub fn class_factory_add_ref() -> u32 {
    2
}

/// Port of `XACT3CF_Release`.
pub fn class_factory_release() -> u32 {
    1
}

/// Port of `IXACT3EngineImpl_QueryInterface` (`IXACTEngine` for `< 0x0300`).
pub fn engine_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_IXACTENGINE) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Port of `XACT3CF_CreateInstance` before FACT engine creation.
pub fn class_factory_create_instance_gate(has_outer: bool, riid: &Guid) -> Result<(), u32> {
    if has_outer {
        return Err(CLASS_E_NOAGGREGATION);
    }
    engine_query_interface(riid)
}

/// Port of `XACT3CF_LockServer`.
pub fn class_factory_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of `IXACT3EngineImpl_Initialize` return conversion (`!ret ? S_OK : E_FAIL`).
pub fn initialize_status(fact_ret: u32) -> u32 {
    if fact_ret == 0 {
        S_OK
    } else {
        E_FAIL
    }
}

/// Port of `IXACT3CueImpl_GetChannelMap` (`XACT3_VER < 0x0300` stub).
pub fn cue_get_channel_map_stub() -> u32 {
    E_NOTIMPL
}

/// Port of `IXACT3CueImpl_SetChannelMap` (`XACT3_VER < 0x0300` stub).
pub fn cue_set_channel_map_stub() -> u32 {
    E_NOTIMPL
}

/// Port of `IXACT3CueImpl_GetChannelVolume` (`XACT3_VER < 0x0300` stub).
pub fn cue_get_channel_volume_stub() -> u32 {
    E_NOTIMPL
}

/// Port of `IXACT3CueImpl_SetChannelVolume` (`XACT3_VER < 0x0300` stub).
pub fn cue_set_channel_volume_stub() -> u32 {
    E_NOTIMPL
}
