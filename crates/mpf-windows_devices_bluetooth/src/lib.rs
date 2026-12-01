//! Portable activation dispatch from Wine `dlls/windows.devices.bluetooth/main.c`.
//!
//! The activation model resolves class names to factory identities without modeling COM plumbing,
//! HSTRING allocation, or factory methods.
pub const MODULE: &str = "windows.devices.bluetooth.dll";
pub const IMPORTS: &str = "bluetoothapis combase setupapi";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 9;

/// The HRESULT returned when a runtime class has no activation factory.
pub type HResult = u32;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

pub const RUNTIME_CLASS_BLUETOOTH_ADAPTER: &str = "Windows.Devices.Bluetooth.BluetoothAdapter";
pub const RUNTIME_CLASS_BLUETOOTH_DEVICE: &str = "Windows.Devices.Bluetooth.BluetoothDevice";
pub const RUNTIME_CLASS_BLUETOOTH_LE_DEVICE: &str = "Windows.Devices.Bluetooth.BluetoothLEDevice";
pub const RUNTIME_CLASS_BLUETOOTH_LE_ADVERTISEMENT_WATCHER: &str =
    "Windows.Devices.Bluetooth.Advertisement.BluetoothLEAdvertisementWatcher";

/// Factory identities selected by Wine's `DllGetActivationFactory` dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    BluetoothAdapter,
    BluetoothDevice,
    BluetoothLeDevice,
    BluetoothLeAdvertisementWatcher,
}

/// Resolves a WinRT runtime class name to its activation factory.
///
/// Wine uses `wcscmp` on the HSTRING raw buffer, so the comparison is case-sensitive and stops at
/// the first NUL. Unknown class names return [`CLASS_E_CLASSNOTAVAILABLE`].
#[must_use]
pub fn dll_get_activation_factory(class_id: &str) -> Result<ActivationFactory, HResult> {
    let class_id = class_id.split('\0').next().unwrap_or_default();
    match class_id {
        RUNTIME_CLASS_BLUETOOTH_ADAPTER => Ok(ActivationFactory::BluetoothAdapter),
        RUNTIME_CLASS_BLUETOOTH_DEVICE => Ok(ActivationFactory::BluetoothDevice),
        RUNTIME_CLASS_BLUETOOTH_LE_DEVICE => Ok(ActivationFactory::BluetoothLeDevice),
        RUNTIME_CLASS_BLUETOOTH_LE_ADVERTISEMENT_WATCHER => {
            Ok(ActivationFactory::BluetoothLeAdvertisementWatcher)
        }
        _ => Err(CLASS_E_CLASSNOTAVAILABLE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_factory_dispatches_all_wine_runtime_classes() {
        assert_eq!(
            dll_get_activation_factory(RUNTIME_CLASS_BLUETOOTH_ADAPTER),
            Ok(ActivationFactory::BluetoothAdapter)
        );
        assert_eq!(
            dll_get_activation_factory(RUNTIME_CLASS_BLUETOOTH_DEVICE),
            Ok(ActivationFactory::BluetoothDevice)
        );
        assert_eq!(
            dll_get_activation_factory(RUNTIME_CLASS_BLUETOOTH_LE_DEVICE),
            Ok(ActivationFactory::BluetoothLeDevice)
        );
        assert_eq!(
            dll_get_activation_factory(RUNTIME_CLASS_BLUETOOTH_LE_ADVERTISEMENT_WATCHER),
            Ok(ActivationFactory::BluetoothLeAdvertisementWatcher)
        );
    }

    #[test]
    fn activation_factory_matches_wcscmp_semantics() {
        assert_eq!(
            dll_get_activation_factory("Windows.Devices.Bluetooth.BluetoothAdapter\0ignored"),
            Ok(ActivationFactory::BluetoothAdapter)
        );
        assert_eq!(
            dll_get_activation_factory("windows.devices.bluetooth.BluetoothAdapter"),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory("Windows.Devices.Bluetooth.BluetoothAdapter "),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory(""),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.devices.bluetooth.dll");
        assert_eq!(IMPORTS, "bluetoothapis combase setupapi");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 9)
        );
    }
}
