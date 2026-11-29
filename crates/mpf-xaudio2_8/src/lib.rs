//! Partial port of Wine's `dlls/xaudio2_7` sources built with `XAUDIO2_VER = 8`.
//!
//! Ported logic includes the ordinal exports, XAudio2 interface selection, factory aggregation and
//! lock-server behavior, callback registration, mastering-voice latch, XAPO interface and helper
//! behavior, built-in FX class dispatch, and the `CreateFX` CLSID resolution and initialization gate.
//! Object allocation, FAudio calls, COM reference counts, and external `CoCreateInstance` calls are
//! not modeled.

mod exports;
mod xaudio2;

pub use exports::{find_by_name, find_by_ordinal, ExportEntry, EXPORTS, MODULE_NAME};
pub use xaudio2::{
    aggregation_gate, calc_input_frames, calc_output_frames, failed,
    get_registration_properties_status, is_equal_guid, resolve_fx_class, should_initialize_fx,
    xapo_cf_lock_server, xapo_create_instance_class, xapo_query_interface, xaudio2_cf_lock_server,
    xaudio2_create_instance_gate, xaudio2_query_interface, CreateFxTarget, Engine, FxClass, Guid,
    XapoInterface, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, CLSID_FX_ECHO,
    CLSID_FX_ECHO27, CLSID_FX_EQ, CLSID_FX_EQ27, CLSID_FX_MASTERING_LIMITER,
    CLSID_FX_MASTERING_LIMITER27, CLSID_FX_REVERB, CLSID_FX_REVERB27, E_INVALIDARG, E_NOINTERFACE,
    E_NOTIMPL, IID_IUNKNOWN, IID_IXAPO, IID_IXAPO27, IID_IXAPO27_PARAMETERS, IID_IXAPO_PARAMETERS,
    IID_IXAUDIO2, S_FALSE, S_OK, XAUDIO2_E_INVALID_CALL, XAUDIO2_VER,
};

#[cfg(test)]
mod checks;
