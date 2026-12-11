//! Portable Vulkan ICD loader logic from Wine's `winevulkan/loader.c`.
//! Global lookup returns a proc identifier, not a callable Vulkan function pointer.
//! Instance extension enumeration filters supplied host properties and driver capabilities.
//! Instance create requests are validated for extensions and layers without creating a handle.
//! Device create requests validate extensions without creating a handle.
//! Instance/device dispatch and the host Vulkan driver are not implemented.
// Copyright 2017 Roderick Colenbrander

mod device_extensions;
mod device_request;
mod instance_extensions;
mod instance_request;

pub use device_request::{ValidatedDeviceRequest, validate_device_create_request};
pub use instance_extensions::{ExtensionProperties, enumerate_instance_extension_properties};
pub use instance_request::{ValidatedInstanceRequest, validate_instance_create_request};

pub const WINE_VULKAN_ICD_VERSION: u32 = 4;
pub const VK_SUCCESS: i32 = 0;
pub const VK_INCOMPLETE: i32 = 5;
/// Vulkan status returned when an ICD is asked to enumerate a particular layer.
pub const VK_ERROR_LAYER_NOT_PRESENT: i32 = -6;
/// Vulkan status returned when a requested instance or device extension is unavailable.
pub const VK_ERROR_EXTENSION_NOT_PRESENT: i32 = -7;

pub fn negotiate_loader_icd_interface_version(supported: Option<&mut u32>) -> i32 {
    let Some(version) = supported else {
        return VK_INCOMPLETE;
    };
    *version = (*version).min(WINE_VULKAN_ICD_VERSION);
    VK_SUCCESS
}

pub fn enumerate_instance_layer_properties(count: &mut u32) -> i32 {
    *count = 0;
    VK_SUCCESS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalProc {
    CreateInstance,
    EnumerateInstanceExtensionProperties,
    EnumerateInstanceLayerProperties,
    EnumerateInstanceVersion,
    GetInstanceProcAddr,
}

/// The global path of `vkGetInstanceProcAddr` (also the only path for a null instance).
pub fn get_global_proc_addr(name: Option<&std::ffi::CStr>) -> Option<GlobalProc> {
    match name?.to_bytes() {
        b"vkCreateInstance" => Some(GlobalProc::CreateInstance),
        b"vkEnumerateInstanceExtensionProperties" => {
            Some(GlobalProc::EnumerateInstanceExtensionProperties)
        }
        b"vkEnumerateInstanceLayerProperties" => Some(GlobalProc::EnumerateInstanceLayerProperties),
        b"vkEnumerateInstanceVersion" => Some(GlobalProc::EnumerateInstanceVersion),
        b"vkGetInstanceProcAddr" => Some(GlobalProc::GetInstanceProcAddr),
        _ => None,
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
