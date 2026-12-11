//! Bounded Wine 11.22 `vkCreateDevice` extension validation.

use std::ffi::CStr;

use crate::VK_ERROR_EXTENSION_NOT_PRESENT;
use crate::device_extensions::CLIENT_DEVICE_EXTENSIONS;

/// Validated client extension flags for a device creation request.
///
/// This owns only the enabled extension flags. It is not a `VkDevice`, ABI
/// create-info, or host-ready extension list. There is no public constructor
/// that bypasses validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedDeviceRequest {
    enabled_extensions: [bool; CLIENT_DEVICE_EXTENSIONS.len()],
}

impl ValidatedDeviceRequest {
    /// Iterates unique enabled client names in Wine's declaration order.
    ///
    /// Duplicate requests set the same flag; input ordering does not change the
    /// returned sequence.
    pub fn enabled_extensions(&self) -> impl Iterator<Item = &'static CStr> {
        CLIENT_DEVICE_EXTENSIONS
            .iter()
            .copied()
            .zip(self.enabled_extensions)
            .filter_map(|(extension_name, enabled)| enabled.then_some(extension_name))
    }
}

/// Validates the extension portion of a Wine 11.22 `vkCreateDevice` request.
///
/// `physical_device_extensions` represents extension capabilities of the
/// already-selected physical device, as known to Wine's Vulkan driver. It is
/// not the extension list for another physical device, nor an implicit promise
/// that a host device can create a device with the same extension set. Each
/// requested name must both occur in Wine's `ALL_VK_CLIENT_DEVICE_EXTS`
/// allowlist and be present in this capability slice, using exact C-string
/// bytes. Thus host-supported extensions excluded from Wine's client list are
/// still rejected. An empty request succeeds; duplicates are accepted and
/// collapsed to one enabled flag.
///
/// The returned value owns its flags and borrows no input. No partial request is
/// published on error. This is only the bounded extension-validation step in
/// Wine's loader: it does not create a device, validate queue or feature
/// structures, allocate or publish a handle, load dispatch, call a host driver,
/// or model create-info/output side effects.
///
/// # Errors
///
/// Returns `VK_ERROR_EXTENSION_NOT_PRESENT` (-7) if any requested name is
/// outside Wine's client allowlist or is not supported by the selected physical
/// device. One unsupported extension rejects the entire request.
pub fn validate_device_create_request(
    enabled_extensions: &[&CStr],
    physical_device_extensions: &[&CStr],
) -> Result<ValidatedDeviceRequest, i32> {
    let mut request = ValidatedDeviceRequest {
        enabled_extensions: [false; CLIENT_DEVICE_EXTENSIONS.len()],
    };

    for extension_name in enabled_extensions {
        let Some(index) = CLIENT_DEVICE_EXTENSIONS
            .iter()
            .position(|known_extension| known_extension == extension_name)
        else {
            return Err(VK_ERROR_EXTENSION_NOT_PRESENT);
        };
        if !physical_device_extensions.contains(extension_name) {
            return Err(VK_ERROR_EXTENSION_NOT_PRESENT);
        }
        request.enabled_extensions[index] = true;
    }

    Ok(request)
}
