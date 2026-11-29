pub const XACT3_VER: u32 = 0x0302;
pub const XACT_CONTENT_VERSION: u32 = 46;
pub const XACT_ENGINE_LOOKAHEAD_DEFAULT: u32 = 250;
pub const XACTNOTIFICATIONTYPE_MAX: usize = 19;

pub const SUPPORTS_WAVE_PROPERTIES: bool = XACT3_VER >= 0x0205;
pub const USES_XACT3_INTERFACES: bool = XACT3_VER >= 0x0300;
pub const SUPPORTS_CUE_OUTPUT_VOICES: bool = XACT3_VER >= 0x0305;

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

/// `CLSID_XACTEngine` for `XACT3_VER=0x0302`: `d3332f02-3dd0-4de9-9aec-20d85c4111b6`.
pub const CLSID_XACTENGINE: Guid = Guid {
    data1: 0xd333_2f02,
    data2: 0x3dd0,
    data3: 0x4de9,
    data4: [0x9a, 0xec, 0x20, 0xd8, 0x5c, 0x41, 0x11, 0xb6],
};

/// `IID_IXACT3Engine` for `XACT3_VER=0x0302`: `e72c1b9a-d717-41c0-81a6-50eb56e80649`.
pub const IID_IXACT3_ENGINE: Guid = Guid {
    data1: 0xe72c_1b9a,
    data2: 0xd717,
    data3: 0x41c0,
    data4: [0x81, 0xa6, 0x50, 0xeb, 0x56, 0xe8, 0x06, 0x49],
};

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_ICLASS_FACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const S_OK: u32 = 0;
pub const E_NOTIMPL: u32 = 0x8000_4001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_FAIL: u32 = 0x8000_4005;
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

const FIRST_NOTIFICATION_TYPE: u8 = 1;
const LAST_NOTIFICATION_TYPE: u8 = 18;

const CUE_PREPARED: u8 = 1;
const CUE_PLAY: u8 = 2;
const CUE_STOP: u8 = 3;
const CUE_DESTROYED: u8 = 4;
const MARKER: u8 = 5;
const SOUND_BANK_DESTROYED: u8 = 6;
const WAVE_BANK_DESTROYED: u8 = 7;
const LOCAL_VARIABLE_CHANGED: u8 = 8;
const WAVE_PREPARED: u8 = 12;
const WAVE_PLAY: u8 = 13;
const WAVE_STOP: u8 = 14;
const WAVE_LOOPED: u8 = 15;
const WAVE_DESTROYED: u8 = 16;
const WAVE_BANK_PREPARED: u8 = 17;
const WAVE_BANK_STREAMING_INVALID_CONTENT: u8 = 18;

/// Port of `xact_notification_type_from_fact`: maps a FACT notification number to XACT3.
///
/// For `XACT3_VER >= 0x0205`, numbers 1..=18 map identically and anything else maps to `0`.
pub fn xact_notification_type_from_fact(ty: u8) -> u8 {
    if (FIRST_NOTIFICATION_TYPE..=LAST_NOTIFICATION_TYPE).contains(&ty) {
        ty
    } else {
        0
    }
}

/// Port of `fact_notification_type_from_xact`: maps an XACT3 notification number to FACT.
///
/// For `XACT3_VER >= 0x0205`, numbers 1..=18 map identically and anything else maps to `0`.
pub fn fact_notification_type_from_xact(ty: u8) -> u8 {
    if (FIRST_NOTIFICATION_TYPE..=LAST_NOTIFICATION_TYPE).contains(&ty) {
        ty
    } else {
        0
    }
}

/// Port of the `flags` chain in `unwrap_notificationdesc`, keyed on the FACT notification number.
pub fn notify_flags(fact_type: u8) -> u32 {
    match fact_type {
        CUE_PREPARED | CUE_PLAY | CUE_STOP | CUE_DESTROYED | MARKER | LOCAL_VARIABLE_CHANGED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE
        }
        WAVE_BANK_DESTROYED | WAVE_BANK_PREPARED | WAVE_BANK_STREAMING_INVALID_CONTENT => {
            NOTIFY_WAVE_BANK
        }
        SOUND_BANK_DESTROYED => NOTIFY_SOUND_BANK,
        WAVE_PLAY | WAVE_STOP | WAVE_LOOPED => {
            NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
        }
        WAVE_PREPARED | WAVE_DESTROYED => NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE,
        _ => 0,
    }
}

#[derive(PartialEq, Eq)]
pub enum NotificationPayload {
    WaveBank,
    SoundBank,
    Wave,
    Cue,
}

/// Port of the payload branch selection in `fact_notification_cb`.
pub fn notification_callback_payload(fact_type: u8) -> Option<NotificationPayload> {
    match fact_type {
        WAVE_BANK_PREPARED | WAVE_BANK_DESTROYED => Some(NotificationPayload::WaveBank),
        SOUND_BANK_DESTROYED => Some(NotificationPayload::SoundBank),
        WAVE_STOP | WAVE_DESTROYED | WAVE_LOOPED | WAVE_PLAY | WAVE_PREPARED => {
            Some(NotificationPayload::Wave)
        }
        CUE_PLAY | CUE_PREPARED | CUE_STOP | CUE_DESTROYED => Some(NotificationPayload::Cue),
        _ => None,
    }
}

/// Port of `XACT3EngineImpl.contexts[XACTNOTIFICATIONTYPE_MAX]`.
#[derive(PartialEq, Eq)]
pub struct NotificationContexts {
    contexts: [Option<usize>; XACTNOTIFICATIONTYPE_MAX],
}

impl NotificationContexts {
    pub fn new() -> Self {
        Self {
            contexts: [None; XACTNOTIFICATIONTYPE_MAX],
        }
    }

    /// Port of the validation and context store in `IXACT3EngineImpl_RegisterNotification`.
    pub fn register(&mut self, notification_type: u8, context: Option<usize>) -> u32 {
        if !(FIRST_NOTIFICATION_TYPE..=LAST_NOTIFICATION_TYPE).contains(&notification_type) {
            return E_INVALIDARG;
        }
        self.contexts[notification_type as usize] = context;
        S_OK
    }

    /// Looks up the registered context for a notification type.
    pub fn context(&self, notification_type: u8) -> Option<usize> {
        self.contexts
            .get(notification_type as usize)
            .copied()
            .flatten()
    }
}

impl Default for NotificationContexts {
    fn default() -> Self {
        Self::new()
    }
}

/// Port of the type-range gate in `IXACT3EngineImpl_UnRegisterNotification`.
///
/// Returns `true` when the notification should be forwarded to FACT; `false` means the C
/// wrapper returns `S_OK` immediately.
pub fn should_forward_unregister_notification(notification_type: u8) -> bool {
    (FIRST_NOTIFICATION_TYPE..=LAST_NOTIFICATION_TYPE).contains(&notification_type)
}

/// Port of `XACT3CF_QueryInterface`.
pub fn class_factory_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_ICLASS_FACTORY) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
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

/// Port of `XACT3CF_LockServer`.
pub fn class_factory_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of `IXACT3EngineImpl_QueryInterface`.
pub fn engine_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_IXACT3_ENGINE) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Port of `XACT3CF_CreateInstance` aggregation and interface validation gates.
pub fn create_instance_gate(has_outer: bool, riid: &Guid) -> Result<(), u32> {
    if has_outer {
        return Err(CLASS_E_NOAGGREGATION);
    }
    engine_query_interface(riid)
}

/// Port of `DllGetClassObject`.
pub fn dll_get_class_object(rclsid: &Guid, riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(rclsid, &CLSID_XACTENGINE) {
        class_factory_query_interface(riid)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// Port of the `#if XACT3_VER >= 0x0300` `pXAudio2` / `pMasteringVoice` warning branches in
/// `IXACT3EngineImpl_Initialize`.
pub fn initialize_xaudio2_fixme_flags(
    has_xaudio2: bool,
    has_mastering_voice: bool,
) -> (bool, bool) {
    if has_xaudio2 {
        (true, has_mastering_voice)
    } else {
        (false, false)
    }
}

/// Port of the return value mapping in `IXACT3EngineImpl_Initialize`.
pub fn initialize_status(fact_ret: u32) -> u32 {
    if fact_ret == 0 {
        S_OK
    } else {
        E_FAIL
    }
}

/// Port of `wrapper_lookup_compare`.
pub fn wrapper_lookup_compare(key: usize, entry_fact: usize) -> i32 {
    (key > entry_fact) as i32 - (key < entry_fact) as i32
}
