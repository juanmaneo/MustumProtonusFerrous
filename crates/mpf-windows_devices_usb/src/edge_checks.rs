use super::*;

const PREFIX: &str = "System.Devices.InterfaceClassGuid:=\"{DEE824EF-729B-4A0E-9C14-B7117D33A817}\" AND System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True AND System.DeviceInterface.WinUsb.UsbVendorId:=";

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// tests/usb.c `test_UsbDevicesStatics`: `RoGetActivationFactory`, `check_interface` for
/// IUnknown/IInspectable/IAgileObject, QI for `IUsbDeviceStatics`, and the final
/// `Release` calls returning 2 then 1.
#[test]
fn activation_and_refcounts_follow_usb_c() {
    let mut statics = UsbDeviceStatics::default();
    assert_eq!(statics.ref_count(), 1);

    let factory = dll_get_activation_factory(&mut statics, &utf16(RUNTIME_CLASS_USB_DEVICE));
    assert_eq!(factory, Ok(Interface::ActivationFactory));
    assert_eq!(statics.ref_count(), 2);

    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_IAGILEOBJECT] {
        assert_eq!(
            statics.query_interface(&iid),
            Ok(Interface::ActivationFactory)
        );
        assert_eq!(statics.release(), 2);
    }

    assert_eq!(
        statics.query_interface(&IID_IUSBDEVICESTATICS),
        Ok(Interface::UsbDeviceStatics)
    );
    assert_eq!(statics.release(), 2, "ok( ref == 2 )");
    assert_eq!(statics.release(), 1, "ok( ref == 1 )");
}

/// tests/usb.c: `GetDeviceSelectorVidPidOnly( statics, 5, 10, NULL )` is `E_INVALIDARG`.
#[test]
fn vid_pid_null_out_is_invalidarg() {
    let statics = UsbDeviceStatics::default();
    assert_eq!(
        statics.get_device_selector_vid_pid_only(5, 10, None),
        E_INVALIDARG
    );
}

/// tests/usb.c: vendor 20, product 23 match the `swprintf` of the format string.
#[test]
fn vid_pid_small_values() {
    let statics = UsbDeviceStatics::default();
    let mut value = String::from("stale");
    assert_eq!(
        statics.get_device_selector_vid_pid_only(20, 23, Some(&mut value)),
        S_OK
    );
    assert_eq!(
        value,
        format!("{PREFIX}20 AND System.DeviceInterface.WinUsb.UsbProductId:=23")
    );
}

/// tests/usb.c: vendor `4294967195` ("Vendor = -101") and product `-1294967195` are printed
/// through `(INT32)` with `%d`.
#[test]
fn vid_pid_values_print_as_int32() {
    let statics = UsbDeviceStatics::default();
    let mut value = String::new();
    let product = (-1_294_967_195_i32) as u32;
    assert_eq!(
        statics.get_device_selector_vid_pid_only(4_294_967_195, product, Some(&mut value)),
        S_OK
    );
    assert_eq!(
        value,
        format!("{PREFIX}-101 AND System.DeviceInterface.WinUsb.UsbProductId:=-1294967195")
    );
}

/// The longest result still fits `WCHAR buffer[254 + 20]` with its NUL.
#[test]
fn vid_pid_extreme_fits_buffer() {
    let s = device_selector_vid_pid_only(0x8000_0000, 0x8000_0000);
    assert!(
        s.ends_with(":=-2147483648 AND System.DeviceInterface.WinUsb.UsbProductId:=-2147483648")
    );
    assert_eq!(s.encode_utf16().count(), 271);
    assert!(s.encode_utf16().count() < 254 + 20);
    assert_eq!(
        device_selector_vid_pid_only(0, 0).encode_utf16().count(),
        251
    );
    assert!(device_selector_vid_pid_only(u32::MAX, 0x7FFF_FFFF)
        .ends_with(":=-1 AND System.DeviceInterface.WinUsb.UsbProductId:=2147483647"));
}

#[test]
fn query_interface_unknown_iid_is_nointerface() {
    let mut statics = UsbDeviceStatics::default();
    let other = Guid {
        data1: 0x1234_5678,
        data2: 1,
        data3: 2,
        data4: [0; 8],
    };
    assert_eq!(statics.query_interface(&other), Err(E_NOINTERFACE));
    assert_eq!(statics.ref_count(), 1);
    assert_eq!(
        statics.query_interface(&IID_IACTIVATIONFACTORY),
        Ok(Interface::ActivationFactory)
    );
    assert_eq!(statics.ref_count(), 2);
}

#[test]
fn refcount_wraps_like_interlocked() {
    let mut statics = UsbDeviceStatics::default();
    assert_eq!(statics.add_ref(), 2);
    assert_eq!(statics.release(), 1);
    assert_eq!(statics.release(), 0);
    assert_eq!(statics.release(), u32::MAX);
    assert_eq!(statics.add_ref(), 0);
}

#[test]
fn stubs_return_notimpl() {
    let statics = UsbDeviceStatics::default();
    assert_eq!(statics.get_iids(), E_NOTIMPL);
    assert_eq!(statics.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(statics.get_trust_level(), E_NOTIMPL);
    assert_eq!(statics.activate_instance(), E_NOTIMPL);
    assert_eq!(statics.get_device_selector(1, 2, IID_IUNKNOWN), E_NOTIMPL);
    assert_eq!(
        statics.get_device_selector_guid_only(IID_IUNKNOWN),
        E_NOTIMPL
    );
    assert_eq!(statics.get_device_class_selector(), E_NOTIMPL);
    assert_eq!(statics.from_id_async(&utf16("USB\\VID_0001")), E_NOTIMPL);
    assert_eq!(statics, UsbDeviceStatics::default());
}

#[test]
fn activation_factory_class_name_matching() {
    let mut statics = UsbDeviceStatics::default();
    let mut nul_terminated = utf16(RUNTIME_CLASS_USB_DEVICE);
    nul_terminated.extend(utf16("\0trailing"));
    assert_eq!(
        dll_get_activation_factory(&mut statics, &nul_terminated),
        Ok(Interface::ActivationFactory)
    );
    for bad in [
        "",
        "Windows.Devices.Usb.UsbDevic",
        "Windows.Devices.Usb.UsbDeviceX",
        "windows.devices.usb.usbdevice",
        "Windows.Devices.Usb.UsbInterface",
    ] {
        assert_eq!(
            dll_get_activation_factory(&mut statics, &utf16(bad)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(statics.ref_count(), 2);
}

#[test]
fn dll_exports_and_constants() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(
        dll_get_class_object(&IID_IUNKNOWN, &IID_IACTIVATIONFACTORY),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(S_OK, 0);
    assert_eq!(E_NOTIMPL as u32, 0x8000_4001);
    assert_eq!(E_NOINTERFACE as u32, 0x8000_4002);
    assert_eq!(E_INVALIDARG as u32, 0x8007_0057);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x8004_0111);
    assert_eq!(IID_IUSBDEVICESTATICS.data1, 0x066B_85A2);
    assert_eq!(RUNTIME_CLASS_USB_DEVICE, "Windows.Devices.Usb.UsbDevice");
}
