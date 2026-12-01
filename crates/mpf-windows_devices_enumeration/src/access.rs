//! `DeviceAccessInformation` defaults and factory behavior from Wine's `access.c`.

use crate::{HResult, InterfaceId, E_NOINTERFACE, E_NOTIMPL, S_OK};

pub const DEVICE_ACCESS_INFORMATION_CLASS_NAME: &str =
    "Windows.Devices.Enumeration.DeviceAccessInformation";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DeviceAccessStatus {
    Allowed = 0,
    DeniedByUser = 1,
    DeniedBySystem = 2,
    Unspecified = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessInterface {
    DeviceAccessInformation,
}

/// Wine returns one fixed dummy token and does not store or invoke access-change handlers.
pub const ACCESS_CHANGED_DUMMY_TOKEN: i64 = 0xdead_beef;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAccessInformation;

impl DeviceAccessInformation {
    pub fn query_interface(&self, iid: InterfaceId) -> Result<AccessInterface, HResult> {
        if iid.is_base() || iid == InterfaceId::DeviceAccessInformation {
            Ok(AccessInterface::DeviceAccessInformation)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    pub fn current_status(&self) -> DeviceAccessStatus {
        DeviceAccessStatus::Allowed
    }

    pub fn add_access_changed(&self) -> i64 {
        ACCESS_CHANGED_DUMMY_TOKEN
    }
    pub fn remove_access_changed(&self, _token: i64) -> HResult {
        S_OK
    }

    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> Vec<u16> {
        hstring_with_nul(DEVICE_ACCESS_INFORMATION_CLASS_NAME)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessStaticsInterface {
    ActivationFactory,
    DeviceAccessInformationStatics,
}

/// The statics interface creates the same allowed-status object for every input, as Wine does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceAccessInformationStatics;

impl DeviceAccessInformationStatics {
    pub fn query_interface(&self, iid: InterfaceId) -> Result<AccessStaticsInterface, HResult> {
        if iid.is_base() || iid == InterfaceId::ActivationFactory {
            Ok(AccessStaticsInterface::ActivationFactory)
        } else if iid == InterfaceId::DeviceAccessInformationStatics {
            Ok(AccessStaticsInterface::DeviceAccessInformationStatics)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    pub fn create_from_id(&self, _device_id: &str) -> DeviceAccessInformation {
        DeviceAccessInformation
    }
    pub fn create_from_device_class_id(&self, _class_id: u128) -> DeviceAccessInformation {
        DeviceAccessInformation
    }
    pub fn create_from_device_class(&self, _device_class: u32) -> DeviceAccessInformation {
        DeviceAccessInformation
    }

    pub fn activate_instance(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }
}

fn hstring_with_nul(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
