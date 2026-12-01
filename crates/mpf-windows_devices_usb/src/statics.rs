//! The `usb_device_statics` object of Wine's `dlls/windows.devices.usb/usbdevice.c`: one
//! object exposing `IActivationFactory` and `IUsbDeviceStatics`.

use crate::com::{
    Guid, Hresult, Interface, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, IID_IACTIVATIONFACTORY,
    IID_IAGILEOBJECT, IID_IINSPECTABLE, IID_IUNKNOWN, IID_IUSBDEVICESTATICS, S_OK,
};

/// `swprintf( buffer, ..., format, (INT32)vendor, (INT32)product )` from
/// `usb_device_statics_GetDeviceSelectorVidPidOnly`.
///
/// The fixed text is 249 characters and each `%d` is at most 11 (`-2147483648`), so the
/// result (at most 271 characters plus NUL) always fits the 274-character buffer.
#[must_use]
pub fn device_selector_vid_pid_only(vendor: u32, product: u32) -> String {
    format!(
        "System.Devices.InterfaceClassGuid:=\"{{DEE824EF-729B-4A0E-9C14-B7117D33A817}}\" \
         AND System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True \
         AND System.DeviceInterface.WinUsb.UsbVendorId:={} \
         AND System.DeviceInterface.WinUsb.UsbProductId:={}",
        vendor as i32, product as i32
    )
}

/// `struct usb_device_statics`. Both interfaces share the reference count, because the
/// `IUsbDeviceStatics` IInspectable methods (`DEFINE_IINSPECTABLE`) forward to the factory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDeviceStatics {
    ref_count: u32,
}

impl Default for UsbDeviceStatics {
    /// The static initializer: `ref = 1`.
    fn default() -> Self {
        Self { ref_count: 1 }
    }
}

impl UsbDeviceStatics {
    /// The current reference count (`impl->ref`, read as `ULONG`).
    #[must_use]
    pub fn ref_count(&self) -> u32 {
        self.ref_count
    }

    /// `factory_QueryInterface` (also reached from `usb_device_statics_QueryInterface`).
    /// A hit adds a reference; a miss returns `E_NOINTERFACE` and leaves the count alone.
    pub fn query_interface(&mut self, iid: &Guid) -> Result<Interface, Hresult> {
        let interface = if *iid == IID_IUNKNOWN
            || *iid == IID_IINSPECTABLE
            || *iid == IID_IAGILEOBJECT
            || *iid == IID_IACTIVATIONFACTORY
        {
            Interface::ActivationFactory
        } else if *iid == IID_IUSBDEVICESTATICS {
            Interface::UsbDeviceStatics
        } else {
            return Err(E_NOINTERFACE);
        };
        self.add_ref();
        Ok(interface)
    }

    /// `factory_AddRef`: `InterlockedIncrement`, wrapping like the 32-bit counter.
    pub fn add_ref(&mut self) -> u32 {
        self.ref_count = self.ref_count.wrapping_add(1);
        self.ref_count
    }

    /// `factory_Release`: `InterlockedDecrement`. The object is static, so it is never freed
    /// and the count wraps below zero like the `LONG` read back as `ULONG`.
    pub fn release(&mut self) -> u32 {
        self.ref_count = self.ref_count.wrapping_sub(1);
        self.ref_count
    }

    /// `factory_GetIids`: a stub.
    #[must_use]
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName`: a stub.
    #[must_use]
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel`: a stub.
    #[must_use]
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a stub.
    #[must_use]
    pub fn activate_instance(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `usb_device_statics_GetDeviceSelector`: a stub.
    #[must_use]
    pub fn get_device_selector(&self, _vendor: u32, _product: u32, _class: Guid) -> Hresult {
        E_NOTIMPL
    }

    /// `usb_device_statics_GetDeviceSelectorGuidOnly`: a stub.
    #[must_use]
    pub fn get_device_selector_guid_only(&self, _class: Guid) -> Hresult {
        E_NOTIMPL
    }

    /// `usb_device_statics_GetDeviceSelectorVidPidOnly`. `value` is the out pointer: `None`
    /// is NULL and gives `E_INVALIDARG`; otherwise it receives
    /// [`device_selector_vid_pid_only`] and the result is `S_OK`.
    pub fn get_device_selector_vid_pid_only(
        &self,
        vendor: u32,
        product: u32,
        value: Option<&mut String>,
    ) -> Hresult {
        let Some(value) = value else {
            return E_INVALIDARG;
        };
        *value = device_selector_vid_pid_only(vendor, product);
        S_OK
    }

    /// `usb_device_statics_GetDeviceClassSelector`: a stub. The `IUsbDeviceClass` argument
    /// is not modelled.
    #[must_use]
    pub fn get_device_class_selector(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `usb_device_statics_FromIdAsync`: a stub.
    #[must_use]
    pub fn from_id_async(&self, _id: &[u16]) -> Hresult {
        E_NOTIMPL
    }
}
