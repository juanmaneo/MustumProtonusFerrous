//! Export metadata and partial helper models for Wine's `dlls/xapofx1_1`.
//!
//! `dlls/xapofx1_1/Makefile.in` sets `MODULE = xapofx1_1.dll`, `XAPOFX1_VER = 1`,
//! `XAUDIO2_VER = 2`, and `PARENTSRC = ../xaudio2_7`, compiling `xapo.c`, `xapofx.c`, and
//! `xaudio_allocator.c` with `xapofx1_1.spec`.
//!
//! [`MODULE_NAME`] and [`EXPORTS`] describe the spec/PE export metadata. The remaining
//! functions model selected helper decisions from `xapofx.c` and `xapo.c`; they are not an
//! implementation of the exported `CreateFX` ABI or of the DLL runtime.
//!
//! Not implemented here: COM objects and vtables, effect/XAPO instances, `CoCreateInstance`,
//! `FAPOFX_CreateFXWithCustomAllocatorEXT`, and the allocator implementation in
//! `xaudio_allocator.c`.

mod exports;
mod xapofx;

pub use exports::{find_by_name, find_by_ordinal, ExportEntry, EXPORTS, MODULE_NAME};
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
mod pe_conformance;
