use crate::{
    Guid, Hresult, DMUS_E_GET_UNSUPPORTED, DMUS_E_SET_UNSUPPORTED, DMUS_E_TYPE_UNSUPPORTED,
    E_NOTIMPL, E_POINTER, S_FALSE, S_OK,
};

/// Parameter type recognized by the Wine chord-map track implementation.
/// This is distinct from `IID_IDirectMusicChordMap`.
pub const GUID_IDIRECT_MUSIC_CHORD_MAP: Guid = Guid {
    data1: 0xd2ac_28ad,
    data2: 0xb39b,
    data3: 0x11d1,
    data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};

/// Pointer-free method cases for `IDirectMusicChordMapTrack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordMapTrackMethod {
    Init,
    InitPlay,
    EndPlay,
    Play,
    GetParam { param_type: Option<Guid> },
    SetParam { param_type: Option<Guid> },
    IsParamSupported { param_type: Option<Guid> },
    AddNotificationType,
    RemoveNotificationType,
    Clone,
    PlayEx,
    GetParamEx,
    SetParamEx,
    Compose,
    Join,
    PersistLoad,
    PersistSave { stream_present: bool },
    PersistIsDirty,
    PersistGetClassId { output_present: bool },
    PersistGetSizeMax,
}

/// Exact HRESULT behavior of the corresponding Wine chord-map track method.
pub fn chordmap_track(method: ChordMapTrackMethod) -> Hresult {
    match method {
        ChordMapTrackMethod::GetParam { param_type: None }
        | ChordMapTrackMethod::SetParam { param_type: None }
        | ChordMapTrackMethod::IsParamSupported { param_type: None } => E_POINTER,
        ChordMapTrackMethod::GetParam {
            param_type: Some(param_type),
        } if param_type != GUID_IDIRECT_MUSIC_CHORD_MAP => DMUS_E_GET_UNSUPPORTED,
        ChordMapTrackMethod::SetParam {
            param_type: Some(param_type),
        } if param_type != GUID_IDIRECT_MUSIC_CHORD_MAP => DMUS_E_SET_UNSUPPORTED,
        ChordMapTrackMethod::IsParamSupported {
            param_type: Some(param_type),
        } if param_type != GUID_IDIRECT_MUSIC_CHORD_MAP => DMUS_E_TYPE_UNSUPPORTED,
        ChordMapTrackMethod::AddNotificationType
        | ChordMapTrackMethod::RemoveNotificationType
        | ChordMapTrackMethod::Compose
        | ChordMapTrackMethod::PersistGetSizeMax => E_NOTIMPL,
        ChordMapTrackMethod::PersistIsDirty => S_FALSE,
        ChordMapTrackMethod::PersistGetClassId {
            output_present: false,
        } => E_POINTER,
        _ => S_OK,
    }
}

/// Pointer-free method cases for `IDirectMusicSignPostTrack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignPostTrackMethod {
    Init,
    InitPlay,
    EndPlay,
    Play,
    GetParam,
    SetParam,
    IsParamSupported,
    AddNotificationType,
    RemoveNotificationType,
    Clone,
    PlayEx,
    GetParamEx,
    SetParamEx,
    Compose,
    Join,
    PersistLoad,
    PersistSave { stream_present: bool },
    PersistIsDirty,
    PersistGetClassId { output_present: bool },
    PersistGetSizeMax,
}

/// Exact HRESULT behavior of the corresponding Wine signpost track method.
pub const fn signpost_track(method: SignPostTrackMethod) -> Hresult {
    match method {
        SignPostTrackMethod::GetParam
        | SignPostTrackMethod::SetParam
        | SignPostTrackMethod::IsParamSupported
        | SignPostTrackMethod::Clone
        | SignPostTrackMethod::GetParamEx
        | SignPostTrackMethod::SetParamEx
        | SignPostTrackMethod::PersistGetSizeMax => E_NOTIMPL,
        SignPostTrackMethod::PersistSave {
            stream_present: false,
        } => E_POINTER,
        SignPostTrackMethod::PersistIsDirty => S_FALSE,
        SignPostTrackMethod::PersistGetClassId {
            output_present: false,
        } => E_POINTER,
        _ => S_OK,
    }
}
