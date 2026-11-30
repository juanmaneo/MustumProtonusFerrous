//! Port of the portable logic in Wine's `dlls/l3codecx.ax/l3codecx.c` and `dlls/l3codecx.ax/l3codecx.ax.spec`.
//!
//! Ported:
//! - The `IClassFactory` object behind `CLSID_MPEGLayer3Decoder`: [`ClassFactory`] and
//!   [`MPEG_LAYER3_DECODER_FACTORY`] (`QueryInterface`, `AddRef`, `Release`, `LockServer`,
//!   `CreateInstance`).
//! - `DllGetClassObject`: [`dll_get_class_object`].
//! - `DllRegisterServer` and `DllUnregisterServer`, with the `REGFILTER2` descriptor they register:
//!   [`dll_register_server`], [`dll_unregister_server`], [`MPEG_LAYER3_DECODER_FILTER`].
//! - The `l3codecx.ax.spec` export table: [`EXPORTS`], [`export_signature`].
//! - The GUIDs, HRESULTs and `REG_PINFLAG_B_OUTPUT` those bodies use.
//!
//! Skipped:
//! - The `TRACE` and `FIXME` output and `debugstr_guid`.
//! - The COM and registry calls: `CoCreateInstance`, `IFilterMapper2`, `__wine_register_resources`
//!   and `__wine_unregister_resources`. They sit behind [`ComHost`]. The port decides the call order
//!   and what each result means; the host performs the calls and holds the mapper pointer and the
//!   `out` pointers. The aggregation `outer` pointer is reduced to a flag.
//! - The C `IClassFactory` vtable and the `WINAPI` calling convention. The vtable entries are
//!   inherent methods.
//! - The `@ stub` model. `l3codecx.ax.spec` has no `@ stub` entries: its three `-private` exports
//!   are real implementations in `l3codecx.c`.

mod class_factory;
mod com;
mod exports;
mod registration;

pub use class_factory::{
    ClassFactory, CLSID_WG_MP3_DECODER, IID_ICLASS_FACTORY, IID_IUNKNOWN,
    MPEG_LAYER3_DECODER_FACTORY,
};
pub use com::{
    is_failed, ComHost, Guid, Hresult, CLASS_E_CLASSNOTAVAILABLE, E_FAIL, E_NOINTERFACE, S_FALSE,
    S_OK,
};
pub use exports::{dll_get_class_object, export_signature, EXPORTS};
pub use registration::{
    dll_register_server, dll_unregister_server, RegFilter2, RegFilterPins2, RegPinTypes,
    CLSID_FILTER_MAPPER2, CLSID_MPEG_LAYER3_DECODER, IID_IFILTER_MAPPER2, MEDIASUBTYPE_MP3,
    MEDIASUBTYPE_PCM, MEDIATYPE_AUDIO, MPEG_LAYER3_DECODER_FILTER, MPEG_LAYER3_FILTER_NAME,
    REG_PINFLAG_B_OUTPUT,
};

/// Builds the deterministic output of the headless class-factory probe.
///
/// This mirrors `DllGetClassObject`, `class_factory_QueryInterface`, `class_factory_AddRef`,
/// `class_factory_Release`, and `class_factory_LockServer` in `l3codecx.c`. It deliberately excludes
/// `CreateInstance`, which delegates to COM activation, and registration, which depends on COM and
/// registry/resource services.
pub fn oracle_expected_output() -> String {
    let (factory_hr, factory) =
        dll_get_class_object(&CLSID_MPEG_LAYER3_DECODER, &IID_ICLASS_FACTORY);
    let (unknown_iid_hr, unknown_iid) = factory
        .expect("the known class and IClassFactory IID must be served")
        .query_interface(&IID_IUNKNOWN);
    let (unsupported_iid_hr, unsupported_iid) = factory
        .expect("the known class and IClassFactory IID must be served")
        .query_interface(&CLSID_WG_MP3_DECODER);
    let (unknown_class_hr, unknown_class) =
        dll_get_class_object(&CLSID_WG_MP3_DECODER, &IID_ICLASS_FACTORY);
    let (known_class_unknown_iid_hr, known_class_unknown_iid) =
        dll_get_class_object(&CLSID_MPEG_LAYER3_DECODER, &CLSID_WG_MP3_DECODER);
    let factory_nonnull = factory.is_some();
    let factory = factory.expect("the known class and IClassFactory IID must be served");

    [
        format!("get_factory_hr={:08x}", factory_hr as u32),
        format!("factory_nonnull={}", u8::from(factory_nonnull)),
        format!("query_iunknown_hr={:08x}", unknown_iid_hr as u32),
        format!("query_iunknown_nonnull={}", u8::from(unknown_iid.is_some())),
        format!("query_unsupported_hr={:08x}", unsupported_iid_hr as u32),
        format!(
            "query_unsupported_null={}",
            u8::from(unsupported_iid.is_none())
        ),
        format!("addref={}", factory.add_ref()),
        format!("release={}", factory.release()),
        format!("lock_true_hr={:08x}", factory.lock_server(true) as u32),
        format!("lock_false_hr={:08x}", factory.lock_server(false) as u32),
        format!("unknown_clsid_hr={:08x}", unknown_class_hr as u32),
        format!("unknown_clsid_null={}", u8::from(unknown_class.is_none())),
        format!(
            "known_unsupported_iid_hr={:08x}",
            known_class_unknown_iid_hr as u32
        ),
        format!(
            "known_unsupported_iid_null={}",
            u8::from(known_class_unknown_iid.is_none())
        ),
    ]
    .join("\n")
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
