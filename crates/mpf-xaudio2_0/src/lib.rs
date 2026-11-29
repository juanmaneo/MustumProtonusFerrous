//! Partial port of the portable XAUDIO2 logic for version 0.

mod class_object;
mod engine;
mod exports;
mod guid;
mod hresult;
mod interfaces;
mod version;
mod xapo;

pub use class_object::{
    aggregation_gate, class_object, xapo_cf_lock_server, xapo_create_instance_class,
    xaudio2_cf_lock_server, xaudio2_create_instance_gate, ClassObject, XapoClass,
    CLSID_AUDIO_REVERB, CLSID_AUDIO_VOLUME_METER, CLSID_FX_REVERB, CLSID_XAUDIO2,
};
pub use engine::Engine;
pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use guid::{is_equal_guid, Guid};
pub use hresult::{
    failed, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, E_NOINTERFACE,
    E_NOTIMPL, S_FALSE, S_OK, XAUDIO2_E_INVALID_CALL,
};
pub use interfaces::{
    xapo_query_interface, xaudio2_query_interface, XapoInterface, IID_IUNKNOWN, IID_IXAPO,
    IID_IXAPO27, IID_IXAPO27_PARAMETERS, IID_IXAPO_PARAMETERS, IID_IXAUDIO2,
};
pub use version::{XAUDIO2_LOOP_INFINITE, XAUDIO2_MAX_LOOP_COUNT, XAUDIO2_VER};
pub use xapo::{calc_input_frames, calc_output_frames, get_registration_properties_status};

#[cfg(test)]
mod checks;
