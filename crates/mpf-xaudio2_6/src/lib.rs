//! Partial port of the portable XAUDIO2 version 6 logic.
//!
//! The crate exposes the version-specific identifiers and constants, class and aggregation
//! gates, interface dispatch, XAPO status helpers, engine callback state, and the private exports.

mod exports;
mod xaudio2;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xaudio2::{
    aggregation_gate, calc_input_frames, calc_output_frames, class_object, failed,
    get_registration_properties_status, is_equal_guid, xapo_cf_lock_server,
    xapo_create_instance_class, xapo_query_interface, xaudio2_cf_lock_server,
    xaudio2_create_instance_gate, xaudio2_query_interface, ClassObject, Engine, Guid, XapoClass,
    XapoInterface, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, CLSID_AUDIO_REVERB,
    CLSID_AUDIO_VOLUME_METER, CLSID_FX_REVERB, CLSID_XAUDIO2, E_INVALIDARG, E_NOINTERFACE,
    E_NOTIMPL, HRESULT, IID_IUNKNOWN, IID_IXAPO, IID_IXAPO27, IID_IXAPO27_PARAMETERS,
    IID_IXAPO_PARAMETERS, IID_IXAUDIO2, S_FALSE, S_OK, XAUDIO2_E_INVALID_CALL,
    XAUDIO2_LOOP_INFINITE, XAUDIO2_MAX_LOOP_COUNT, XAUDIO2_VER,
};

#[cfg(test)]
mod checks;
