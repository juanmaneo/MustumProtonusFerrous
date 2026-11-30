use crate::{
    dll_can_unload_now, dll_get_class_object, ClassFactory, Guid, Hresult, CLSID_WG_WMV_DECODER,
    CLSID_WMVDECODER_MFT, IID_ICLASSFACTORY, IID_IUNKNOWN,
};

/// Builds the deterministic probe output for `DllGetClassObject` and `DllCanUnloadNow`.
///
/// The probe intentionally avoids registration and decoder activation, which have external effects.
pub fn oracle_expected_output() -> String {
    let iid_dispatch = Guid::new(0x0002_0400, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    let status =
        |result: Result<ClassFactory, Hresult>| result.map(|_| 0).unwrap_or_else(|hr| hr) as u32;

    format!(
        "wmv_classfactory=0x{:08x}\nwmv_iunknown=0x{:08x}\nwmv_idispatch=0x{:08x}\nunknown_clsid=0x{:08x}\ncan_unload_now=0x{:08x}",
        status(dll_get_class_object(
            &CLSID_WMVDECODER_MFT,
            &IID_ICLASSFACTORY
        )),
        status(dll_get_class_object(&CLSID_WMVDECODER_MFT, &IID_IUNKNOWN)),
        status(dll_get_class_object(&CLSID_WMVDECODER_MFT, &iid_dispatch)),
        status(dll_get_class_object(&CLSID_WG_WMV_DECODER, &IID_ICLASSFACTORY)),
        dll_can_unload_now() as u32,
    )
}
