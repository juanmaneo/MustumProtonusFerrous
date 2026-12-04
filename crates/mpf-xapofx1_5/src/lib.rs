//! Partial port of Wine's `dlls/xapofx1_5`.
//!
//! `dlls/xapofx1_5/Makefile.in` sets `MODULE = xapofx1_5.dll`, `XAPOFX1_VER = 5`,
//! `XAUDIO2_VER = 7`, and `PARENTSRC = ../xaudio2_7`, compiling `xapo.c`, `xapofx.c`, and
//! `xaudio_allocator.c` with `xapofx1_5.spec`.
//!
//! Ported:
//! - `xapofx1_5.spec` export table and module name: [`MODULE_NAME`], [`EXPORTS`],
//!   [`find_by_name`].
//! - `CreateFX` CLSID mapping from `xapofx.c`: [`resolve_fx_class`], [`FxClass`],
//!   [`CreateFxTarget`].
//! - `xapocf_CreateInstance`, `xapocf_LockServer`, `XAPOFX_QueryInterface`,
//!   `XAPOFX_CalcInputFrames`, `XAPOFX_CalcOutputFrames`, `XAPO_GetRegistrationProperties`
//!   from `xapo.c`.
//!
//! Skipped:
//! - `FAPOFX_CreateFXWithCustomAllocatorEXT`, `CoCreateInstance`, COM vtables, and `xaudio_allocator.c`.

mod exports;
mod xapofx;

pub use exports::{find_by_name, find_by_ordinal, ExportEntry, ExportTarget, EXPORTS, MODULE_NAME};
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
#[cfg(test)]
mod pe_checks;
