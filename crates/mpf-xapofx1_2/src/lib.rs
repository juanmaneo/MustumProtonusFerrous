//! Export metadata and partial helper logic for Wine's `dlls/xapofx1_2`.
//!
//! `dlls/xapofx1_2/Makefile.in` builds `xapofx1_2.dll` from `xapo.c`, `xapofx.c`, and
//! `xaudio_allocator.c`. This crate does not implement that DLL or its COM/audio runtime.
//! It records the `.spec` export metadata and provides existing partial helper models for
//! selected source routines; those helpers are not a complete or loadable port.
//!
//! The export table and module name are [`MODULE_NAME`], [`EXPORTS`], and [`find_by_name`].

mod exports;
mod xapofx;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xapofx::{
    aggregation_gate, calc_input_frames, calc_output_frames, failed,
    get_registration_properties_status, is_equal_guid, resolve_fx_class, xapo_cf_lock_server,
    xapo_create_instance_class, xapo_query_interface, CreateFxTarget, FxClass, Guid, XapoInterface,
    CLASS_E_NOAGGREGATION, CLSID_FX_ECHO, CLSID_FX_ECHO27, CLSID_FX_EQ, CLSID_FX_EQ27,
    CLSID_FX_MASTERING_LIMITER, CLSID_FX_MASTERING_LIMITER27, CLSID_FX_REVERB, CLSID_FX_REVERB27,
    E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, IID_IUNKNOWN, IID_IXAPO, IID_IXAPO27,
    IID_IXAPO27_PARAMETERS, IID_IXAPO_PARAMETERS, S_FALSE, S_OK, XAPOFX1_VER, XAUDIO2_VER,
};

#[cfg(test)]
mod checks;
