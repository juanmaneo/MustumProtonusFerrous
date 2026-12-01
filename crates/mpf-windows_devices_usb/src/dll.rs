//! The DLL exports: `DllGetClassObject` and `DllGetActivationFactory` from Wine's
//! `dlls/windows.devices.usb/main.c`, and `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`.

use crate::com::{
    Guid, Hresult, Interface, CLASS_E_CLASSNOTAVAILABLE, IID_IACTIVATIONFACTORY, S_FALSE,
};
use crate::statics::UsbDeviceStatics;

/// `RuntimeClass_Windows_Devices_Usb_UsbDevice`, from `runtimeclass UsbDevice` in `classes.idl`.
pub const RUNTIME_CLASS_USB_DEVICE: &str = "Windows.Devices.Usb.UsbDevice";

/// `DllCanUnloadNow`: the spec exports it without a DLL-local body, so the `winecrt0`
/// default, which always returns `S_FALSE`, is used.
#[must_use]
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// `DllGetClassObject`: a stub that provides no class objects.
#[must_use]
pub fn dll_get_class_object(_clsid: &Guid, _riid: &Guid) -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllGetActivationFactory`. `class_id` is the HSTRING raw buffer (empty for the NULL
/// HSTRING), compared with `wcscmp`, so it ends at its first NUL. `statics` is the DLL's
/// single factory object; a match adds a reference to it.
pub fn dll_get_activation_factory(
    statics: &mut UsbDeviceStatics,
    class_id: &[u16],
) -> Result<Interface, Hresult> {
    let end = class_id
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(class_id.len());
    if !class_id[..end]
        .iter()
        .copied()
        .eq(RUNTIME_CLASS_USB_DEVICE.encode_utf16())
    {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    statics
        .query_interface(&IID_IACTIVATIONFACTORY)
        .or(Err(CLASS_E_CLASSNOTAVAILABLE))
}
