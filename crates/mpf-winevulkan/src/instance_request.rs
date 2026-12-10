//! Bounded Wine 11.22 instance request validation, before backend host preparation.

use std::ffi::CStr;

use crate::instance_extensions::{CLIENT_INSTANCE_EXTENSIONS, is_instance_extension_supported};
use crate::{VK_ERROR_EXTENSION_NOT_PRESENT, VK_ERROR_LAYER_NOT_PRESENT};

/// Validated client extension flags for a layer-free instance creation request.
///
/// This is the owned equivalent of the loader's `vulkan_instance_extensions`,
/// not a `VkInstance`, ABI create-info, or final host extension list. It records
/// only requested extensions, not every capability supported by the driver.
/// A backend must still map these client flags and add its required host flags.
/// There is no public constructor that bypasses validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedInstanceRequest {
    enabled_extensions: [bool; CLIENT_INSTANCE_EXTENSIONS.len()],
}

impl ValidatedInstanceRequest {
    /// Iterates unique enabled client names in Wine's client declaration order.
    ///
    /// Duplicate requests set the same flag. Input ordering therefore does not
    /// change the validated set, as in `loader.c:353-359`. This is **not** host
    /// ordering or a host-ready list: in particular, Win32 surface is retained
    /// for a graphics driver to map, never silently dropped or renamed here.
    pub fn enabled_extensions(&self) -> impl Iterator<Item = &'static CStr> {
        CLIENT_INSTANCE_EXTENSIONS
            .iter()
            .copied()
            .zip(self.enabled_extensions)
            .filter_map(|(extension_name, enabled)| enabled.then_some(extension_name))
    }
}

/// Validates the extension and explicit-layer portion of an instance request.
///
/// `client_extensions` is the initialized Wine graphics driver's advertised
/// `vulkan_funcs.client_extensions`, the same production capability input used
/// by [`crate::enumerate_instance_extension_properties`]. It is not the raw
/// host extension list or a previous instance's enabled set. Initialization
/// must already have succeeded; no initialization outcome is simulated here.
///
/// Extensions are checked before layers, matching the loader check followed by
/// the downstream `win32u` layer check. Each requested name must match Wine's
/// client allowlist and a driver capability using exact C-string bytes. An
/// empty extension request succeeds, regardless of unused driver capabilities.
/// Duplicates are accepted and accumulated into a single flag per extension.
/// Host enumeration order, specification versions, dependencies, and API
/// versions are not additional validation criteria in this bounded operation.
///
/// The returned value owns its flags and does not borrow any input. No caller
/// output is accepted or mutated, and no partial request is published on error.
/// This is deliberately not `vkCreateInstance`: in Wine's loader an extension
/// failure returns before the instance output is written, while backend failures,
/// including layer rejection, clear it. Allocation can also fail before the output
/// is written. Neither allocation nor those output side effects are represented here.
///
/// # Errors
///
/// Returns `VK_ERROR_EXTENSION_NOT_PRESENT` (-7) for an unknown name or a
/// capability the driver does not advertise, even when layers were requested.
/// Otherwise, any nonempty `enabled_layers` returns `VK_ERROR_LAYER_NOT_PRESENT`
/// (-6), including a slice containing an empty layer name. No host layer lookup
/// is performed. Success returns the validated request, not a created instance.
pub fn validate_instance_create_request(
    enabled_layers: &[&CStr],
    enabled_extensions: &[&CStr],
    client_extensions: &[&CStr],
) -> Result<ValidatedInstanceRequest, i32> {
    let mut request = ValidatedInstanceRequest {
        enabled_extensions: [false; CLIENT_INSTANCE_EXTENSIONS.len()],
    };

    for extension_name in enabled_extensions {
        if !is_instance_extension_supported(extension_name, client_extensions) {
            return Err(VK_ERROR_EXTENSION_NOT_PRESENT);
        }
        if let Some(index) = CLIENT_INSTANCE_EXTENSIONS
            .iter()
            .position(|known_extension| known_extension == extension_name)
        {
            request.enabled_extensions[index] = true;
        }
    }

    // Wine rejects explicit layers downstream, after loader extension validation.
    if !enabled_layers.is_empty() {
        return Err(VK_ERROR_LAYER_NOT_PRESENT);
    }

    Ok(request)
}
