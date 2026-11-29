//! Portable `xactengine3_6` constants, GUIDs, notification maps, and COM/version gates.
//!
//! Built with `XACT3_VER = 0x0306` (`dlls/xactengine3_6/Makefile.in`).
//! In `0x0306`, `XACT3_VER >= 0x0205`, `XACT3_VER >= 0x0300`, and `XACT3_VER >= 0x0305`
//! hold, so `IXACT3Cue` includes the output-voice stubs and `IID_IXACT3Engine` uses the
//! post-0x0304 IID.

/// Version macro from `dlls/xactengine3_6/Makefile.in` (`-DXACT3_VER=0x0306`).
pub const XACT3_VER: u32 = 0x0306;

/// `XACTNOTIFICATIONTYPE_MAX` from `xact_dll.c` (`WAVEBANKSTREAMING_INVALIDCONTENT + 1`).
pub const XACTNOTIFICATIONTYPE_MAX: usize = 19;

/// Whether `IXACT3Cue` exposes `SetOutputVoices` and `SetOutputVoiceMatrix` (`XACT3_VER >= 0x0305`).
pub const HAS_CUE_OUTPUT_VOICES: bool = true;

/// Number of entries in `XACT3Cue_Vtbl` for `XACT3_VER = 0x0306`.
pub const CUE_VTBL_METHOD_COUNT: usize = 12;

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

/// `CLSID_XACTEngine` for `XACT3_VER = 0x0306` (`248d8a3b-6256-44d3-a018-2ac96c459f47`).
pub const CLSID_XACTENGINE: Guid = Guid {
    data1: 0x248d_8a3b,
    data2: 0x6256,
    data3: 0x44d3,
    data4: [0xa0, 0x18, 0x2a, 0xc9, 0x6c, 0x45, 0x9f, 0x47],
};

/// `IID_IXACT3Engine` for `XACT3_VER >= 0x0305` (`b1ee676a-d9cd-4d2a-89a8-fa53eb9e480b`).
pub const IID_IXACT3ENGINE: Guid = Guid {
    data1: 0xb1ee_676a,
    data2: 0xd9cd,
    data3: 0x4d2a,
    data4: [0x89, 0xa8, 0xfa, 0x53, 0xeb, 0x9e, 0x48, 0x0b],
};

/// `IID_IUnknown` (`00000000-0000-0000-c000-000000000046`).
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IClassFactory` (`00000001-0000-0000-c000-000000000046`).
pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 0x0000_0001,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const S_OK: u32 = 0;
pub const E_NOTIMPL: u32 = 0x8000_4001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_INVALIDARG: u32 = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: u32 = 0x8004_0111;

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

pub const XACTNOTIFICATIONTYPE_CUEPREPARED: u8 = 1;
pub const XACTNOTIFICATIONTYPE_CUEPLAY: u8 = 2;
pub const XACTNOTIFICATIONTYPE_CUESTOP: u8 = 3;
pub const XACTNOTIFICATIONTYPE_CUEDESTROYED: u8 = 4;
pub const XACTNOTIFICATIONTYPE_MARKER: u8 = 5;
pub const XACTNOTIFICATIONTYPE_SOUNDBANKDESTROYED: u8 = 6;
pub const XACTNOTIFICATIONTYPE_WAVEBANKDESTROYED: u8 = 7;
pub const XACTNOTIFICATIONTYPE_LOCALVARIABLECHANGED: u8 = 8;
pub const XACTNOTIFICATIONTYPE_GLOBALVARIABLECHANGED: u8 = 9;
pub const XACTNOTIFICATIONTYPE_GUICONNECTED: u8 = 10;
pub const XACTNOTIFICATIONTYPE_GUIDISCONNECTED: u8 = 11;
pub const XACTNOTIFICATIONTYPE_WAVEPREPARED: u8 = 12;
pub const XACTNOTIFICATIONTYPE_WAVEPLAY: u8 = 13;
pub const XACTNOTIFICATIONTYPE_WAVESTOP: u8 = 14;
pub const XACTNOTIFICATIONTYPE_WAVELOOPED: u8 = 15;
pub const XACTNOTIFICATIONTYPE_WAVEDESTROYED: u8 = 16;
pub const XACTNOTIFICATIONTYPE_WAVEBANKPREPARED: u8 = 17;
pub const XACTNOTIFICATIONTYPE_WAVEBANKSTREAMING_INVALIDCONTENT: u8 = 18;

/// Last valid XACT3 notification number, `WAVEBANKSTREAMING_INVALIDCONTENT`.
const LAST_NOTIFICATION_TYPE: u8 = XACTNOTIFICATIONTYPE_WAVEBANKSTREAMING_INVALIDCONTENT;

/// `xact_notification_type_from_fact`: maps a FACT notification number to the XACT3 one.
///
/// Numbers outside 1 to 18 map to `0`.
pub fn xact_notification_type_from_fact(ty: u8) -> u8 {
    if (XACTNOTIFICATIONTYPE_CUEPREPARED..=LAST_NOTIFICATION_TYPE).contains(&ty) {
        ty
    } else {
        0
    }
}

/// `fact_notification_type_from_xact`: maps an XACT3 notification number to the FACT one.
///
/// Numbers outside 1 to 18 map to `0`.
pub fn fact_notification_type_from_xact(ty: u8) -> u8 {
    if (XACTNOTIFICATIONTYPE_CUEPREPARED..=LAST_NOTIFICATION_TYPE).contains(&ty) {
        ty
    } else {
        0
    }
}

/// The `flags` chain in `unwrap_notificationdesc`, keyed on the FACT notification number.
///
/// Types the chain does not list (`GLOBALVARIABLECHANGED`, `GUICONNECTED`, `GUIDISCONNECTED`,
/// and anything unknown) select no fields.
pub fn notify_flags(fact_type: u8) -> u32 {
    match fact_type {
        XACTNOTIFICATIONTYPE_CUEPREPARED
        | XACTNOTIFICATIONTYPE_CUEPLAY
        | XACTNOTIFICATIONTYPE_CUESTOP
        | XACTNOTIFICATIONTYPE_CUEDESTROYED
        | XACTNOTIFICATIONTYPE_MARKER
        | XACTNOTIFICATIONTYPE_LOCALVARIABLECHANGED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE
        }
        XACTNOTIFICATIONTYPE_WAVEBANKDESTROYED
        | XACTNOTIFICATIONTYPE_WAVEBANKPREPARED
        | XACTNOTIFICATIONTYPE_WAVEBANKSTREAMING_INVALIDCONTENT => NOTIFY_WAVE_BANK,
        XACTNOTIFICATIONTYPE_SOUNDBANKDESTROYED => NOTIFY_SOUND_BANK,
        XACTNOTIFICATIONTYPE_WAVEPLAY
        | XACTNOTIFICATIONTYPE_WAVESTOP
        | XACTNOTIFICATIONTYPE_WAVELOOPED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
        }
        XACTNOTIFICATIONTYPE_WAVEPREPARED | XACTNOTIFICATIONTYPE_WAVEDESTROYED => {
            NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE
        }
        _ => 0,
    }
}

/// Payload variant dispatched by `fact_notification_cb` in `xact_dll.c`.
#[derive(PartialEq, Eq)]
pub enum CallbackNotificationKind {
    WaveBank,
    SoundBank,
    Wave,
    Cue,
}

/// Selects the payload branch taken by `fact_notification_cb` for `XACT3_VER >= 0x0205`.
///
/// Returns `None` for types that `fact_notification_cb` drops with `FIXME("Unsupported callback type")`.
pub fn callback_notification_kind(fact_type: u8) -> Option<CallbackNotificationKind> {
    match fact_type {
        XACTNOTIFICATIONTYPE_WAVEBANKPREPARED | XACTNOTIFICATIONTYPE_WAVEBANKDESTROYED => {
            Some(CallbackNotificationKind::WaveBank)
        }
        XACTNOTIFICATIONTYPE_SOUNDBANKDESTROYED => Some(CallbackNotificationKind::SoundBank),
        XACTNOTIFICATIONTYPE_WAVEPREPARED
        | XACTNOTIFICATIONTYPE_WAVEPLAY
        | XACTNOTIFICATIONTYPE_WAVESTOP
        | XACTNOTIFICATIONTYPE_WAVELOOPED
        | XACTNOTIFICATIONTYPE_WAVEDESTROYED => Some(CallbackNotificationKind::Wave),
        XACTNOTIFICATIONTYPE_CUEPREPARED
        | XACTNOTIFICATIONTYPE_CUEPLAY
        | XACTNOTIFICATIONTYPE_CUESTOP
        | XACTNOTIFICATIONTYPE_CUEDESTROYED => Some(CallbackNotificationKind::Cue),
        _ => None,
    }
}

/// Type-range gate from `IXACT3EngineImpl_RegisterNotification`.
///
/// Rejects notification types outside `1..=18` with `E_INVALIDARG`; otherwise returns the
/// mapped FACT notification type.
pub fn register_notification_type(xact_type: u8) -> Result<u8, u32> {
    if !(XACTNOTIFICATIONTYPE_CUEPREPARED..=LAST_NOTIFICATION_TYPE).contains(&xact_type) {
        return Err(E_INVALIDARG);
    }
    Ok(fact_notification_type_from_xact(xact_type))
}

/// Type-range gate from `IXACT3EngineImpl_UnRegisterNotification`.
///
/// Out-of-range notification types short-circuit with `S_OK` (`None`); valid types
/// proceed with the mapped FACT notification type (`Some`).
pub fn unregister_notification_type(xact_type: u8) -> Option<u8> {
    if !(XACTNOTIFICATIONTYPE_CUEPREPARED..=LAST_NOTIFICATION_TYPE).contains(&xact_type) {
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

/// Port of `XACT3CF_AddRef`: static class factory always returns `2`.
pub fn class_factory_add_ref() -> u32 {
    2
}

/// Port of `XACT3CF_Release`: static class factory always returns `1`.
pub fn class_factory_release() -> u32 {
    1
}

/// Port of the aggregation gate in `XACT3CF_CreateInstance`.
pub fn class_factory_create_instance_gate(has_outer: bool) -> Result<(), u32> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of `XACT3CF_LockServer`: stub that ignores `dolock` and returns `S_OK`.
pub fn class_factory_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of `DllGetClassObject`: matches `CLSID_XACTENGINE` and delegates to `XACT3CF_QueryInterface`.
pub fn dll_get_class_object(rclsid: &Guid, riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(rclsid, &CLSID_XACTENGINE) {
        class_factory_query_interface(riid)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// Port of `IXACT3EngineImpl_QueryInterface`: serves `IUnknown` and `IID_IXACT3Engine`.
pub fn engine_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_IXACT3ENGINE) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Port of `IXACT3EngineImpl_PrepareInMemoryWave` (`XACT3_VER >= 0x0205`): stub returning `E_NOTIMPL`.
pub fn prepare_in_memory_wave_stub() -> u32 {
    E_NOTIMPL
}

/// Port of `IXACT3EngineImpl_PrepareStreamingWave` (`XACT3_VER >= 0x0205`): stub returning `E_NOTIMPL`.
pub fn prepare_streaming_wave_stub() -> u32 {
    E_NOTIMPL
}

/// Port of `IXACT3CueImpl_SetOutputVoices` (`XACT3_VER >= 0x0305`): stub returning `S_OK`.
pub fn cue_set_output_voices_stub() -> u32 {
    S_OK
}

/// Port of `IXACT3CueImpl_SetOutputVoiceMatrix` (`XACT3_VER >= 0x0305`): stub returning `S_OK`.
pub fn cue_set_output_voice_matrix_stub() -> u32 {
    S_OK
}
