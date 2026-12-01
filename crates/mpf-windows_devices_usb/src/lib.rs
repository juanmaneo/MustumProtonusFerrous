//! Port of the portable logic in Wine's `dlls/windows.devices.usb/` (`main.c`, `usbdevice.c`)
//! and the `DllCanUnloadNow` export of `windows.devices.usb.spec` (`libs/winecrt0/dll_canunload.c`).
//!
//! Ported:
//! - `usb_device_statics_GetDeviceSelectorVidPidOnly`: the AQS selector string built by
//!   `swprintf` with both IDs cast to `INT32` ([`device_selector_vid_pid_only`]) and the
//!   `E_INVALIDARG` check for a NULL out pointer
//!   ([`UsbDeviceStatics::get_device_selector_vid_pid_only`]).
//! - `factory_QueryInterface` (and the forwarded `usb_device_statics_QueryInterface`):
//!   `IUnknown`/`IInspectable`/`IAgileObject`/`IActivationFactory` give the factory,
//!   `IUsbDeviceStatics` gives the statics, anything else gives `E_NOINTERFACE`
//!   ([`UsbDeviceStatics::query_interface`]).
//! - The shared reference count of the static object, starting at 1
//!   ([`UsbDeviceStatics::add_ref`], [`UsbDeviceStatics::release`]).
//! - Every `FIXME` stub, which returns `E_NOTIMPL`: `GetIids`, `GetRuntimeClassName`,
//!   `GetTrustLevel`, `ActivateInstance`, `GetDeviceSelector`, `GetDeviceSelectorGuidOnly`,
//!   `GetDeviceClassSelector` and `FromIdAsync`.
//! - `DllGetActivationFactory` class-name dispatch with `wcscmp` semantics
//!   ([`dll_get_activation_factory`]), `DllGetClassObject` (always
//!   `CLASS_E_CLASSNOTAVAILABLE`, [`dll_get_class_object`]) and `DllCanUnloadNow` (always
//!   `S_FALSE`, [`dll_can_unload_now`]).
//!
//! Skipped:
//! - COM vtables, `CONTAINING_RECORD`, interlocked operations, HSTRING allocation and the
//!   `TRACE`/`FIXME` debug output.
//! - The `WindowsCreateString` failure path (out of memory) of `GetDeviceSelectorVidPidOnly`.
//!
//! Divergences from C:
//! - `QueryInterface` and `DllGetActivationFactory` return an [`Interface`] tag in place of
//!   writing `*out`/`*factory`; on failure the C code stores NULL there.
//! - HSTRINGs are `String`/`&[u16]`; the out-pointer argument of `GetDeviceSelectorVidPidOnly`
//!   is `Option<&mut String>`, with `None` standing for NULL. Other NULL out pointers are
//!   not representable and are not checked by the reference either.
//! - The object is a value owned by the caller rather than a process-wide static.

mod com;
mod dll;
mod statics;

pub use com::{
    Guid, Hresult, Interface, CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL,
    IID_IACTIVATIONFACTORY, IID_IAGILEOBJECT, IID_IINSPECTABLE, IID_IUNKNOWN,
    IID_IUSBDEVICESTATICS, S_FALSE, S_OK,
};
pub use dll::{
    dll_can_unload_now, dll_get_activation_factory, dll_get_class_object, RUNTIME_CLASS_USB_DEVICE,
};
pub use statics::{device_selector_vid_pid_only, UsbDeviceStatics};

pub const MODULE: &str = "windows.devices.usb.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 3;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.devices.usb.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 3)
        );
    }
}
