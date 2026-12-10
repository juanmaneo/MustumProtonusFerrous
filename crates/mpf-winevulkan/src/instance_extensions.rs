//! The successful-host-enumeration portion of Wine 11.22 `loader.c:468-508`.

use std::ffi::CStr;

use crate::{VK_ERROR_LAYER_NOT_PRESENT, VK_INCOMPLETE, VK_SUCCESS};

// Wine 11.22 include/wine/vulkan.h:23988-24005 (ALL_VK_CLIENT_INSTANCE_EXTS).
pub(crate) const CLIENT_INSTANCE_EXTENSIONS: [&CStr; 17] = [
    c"VK_EXT_debug_report",
    c"VK_EXT_debug_utils",
    c"VK_EXT_layer_settings",
    c"VK_EXT_surface_maintenance1",
    c"VK_EXT_swapchain_colorspace",
    c"VK_EXT_validation_features",
    c"VK_EXT_validation_flags",
    c"VK_KHR_device_group_creation",
    c"VK_KHR_external_fence_capabilities",
    c"VK_KHR_external_memory_capabilities",
    c"VK_KHR_external_semaphore_capabilities",
    c"VK_KHR_get_physical_device_properties2",
    c"VK_KHR_get_surface_capabilities2",
    c"VK_KHR_portability_enumeration",
    c"VK_KHR_surface",
    c"VK_KHR_surface_maintenance1",
    c"VK_KHR_win32_surface",
];

const WIN32_SURFACE: ExtensionProperties<'static> = ExtensionProperties {
    extension_name: c"VK_KHR_win32_surface",
    spec_version: 6,
};

/// A borrowed, non-ABI view of a Vulkan extension property.
///
/// Names retain their original C-string bytes; versions are copied without
/// clamping. This type does not have the layout of `VkExtensionProperties`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtensionProperties<'a> {
    /// The host-provided, NUL-terminated extension name.
    pub extension_name: &'a CStr,
    /// The host-provided extension specification version.
    pub spec_version: u32,
}

/// Filters and copies instance extensions using Wine 11.22 loader policy.
///
/// `host_properties` is a completed, successful host enumeration.
/// `client_extensions` lists capabilities advertised by the Wine graphics
/// driver, corresponding to `vulkan_funcs.client_extensions`, not extensions
/// enabled on a particular instance. Neither input is a default or a callback.
/// Host initialization, allocation, enumeration retries, and host failures are
/// outside this bounded algorithm.
///
/// A host property is visible only if its name is both in Wine's client
/// allowlist and in `client_extensions`. Host order, duplicates, and versions
/// are preserved. If the driver advertises `VK_KHR_win32_surface`, a property
/// with specification version 6 is appended, even if the host already listed it.
/// Other driver capabilities alone do not synthesize host properties.
///
/// With `properties == None`, the input count is ignored and the total visible
/// count is returned. Otherwise, at most `min(*count, properties.len())` entries
/// are written, `*count` becomes the number written, and the remaining output
/// entries are unchanged. Slice lengths and counts use `usize` rather than the
/// Vulkan ABI's `uint32_t`; clamping to the slice makes an oversized caller
/// count safe without inventing an additional Vulkan error.
///
/// Returns `VK_SUCCESS` if all visible entries fit, or `VK_INCOMPLETE` if any
/// were omitted. A zero-capacity output is incomplete only for a nonempty list.
///
/// # Errors
///
/// Any non-null `layer_name`, including an empty string, returns
/// `VK_ERROR_LAYER_NOT_PRESENT` without changing the count or output.
#[must_use]
pub fn enumerate_instance_extension_properties<'a>(
    layer_name: Option<&CStr>,
    host_properties: &[ExtensionProperties<'a>],
    client_extensions: &[&CStr],
    count: &mut usize,
    properties: Option<&mut [ExtensionProperties<'a>]>,
) -> i32 {
    if layer_name.is_some() {
        return VK_ERROR_LAYER_NOT_PRESENT;
    }

    let visible_host_properties = host_properties.iter().copied().filter(|property| {
        is_instance_extension_supported(property.extension_name, client_extensions)
    });
    let win32_surface = client_extensions
        .contains(&WIN32_SURFACE.extension_name)
        .then_some(WIN32_SURFACE);
    let visible_properties = visible_host_properties.chain(win32_surface);

    let Some(output) = properties else {
        *count = visible_properties.count();
        return VK_SUCCESS;
    };

    let capacity = (*count).min(output.len());
    let mut written = 0;
    let mut result = VK_SUCCESS;
    for property in visible_properties {
        if written == capacity {
            result = VK_INCOMPLETE;
            break;
        }
        output[written] = property;
        written += 1;
    }
    *count = written;
    result
}

pub(crate) fn is_instance_extension_supported(
    extension_name: &CStr,
    client_extensions: &[&CStr],
) -> bool {
    CLIENT_INSTANCE_EXTENSIONS.contains(&extension_name)
        && client_extensions.contains(&extension_name)
}
