//! Public API cases for Wine 11.22 instance request validation (loader.c:353-359).

use std::ffi::CStr;

use mpf_winevulkan::{
    VK_ERROR_EXTENSION_NOT_PRESENT, VK_ERROR_LAYER_NOT_PRESENT, ValidatedInstanceRequest,
    validate_instance_create_request,
};

// Independent oracle: include/wine/vulkan.h:23988-24005.
const WINE_CLIENT_INSTANCE_EXTENSIONS: [&CStr; 17] = [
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

fn enabled_names(request: &ValidatedInstanceRequest) -> Vec<&'static CStr> {
    request.enabled_extensions().collect()
}

fn expect_request(
    result: Result<ValidatedInstanceRequest, i32>,
    message: &str,
) -> ValidatedInstanceRequest {
    result.expect(message)
}

#[test]
fn extension_not_present_status_matches_vulkan() {
    assert_eq!(
        VK_ERROR_EXTENSION_NOT_PRESENT, -7,
        "missing extension must return the Vulkan error value"
    );
}

#[test]
fn empty_request_succeeds_with_no_enabled_extensions() {
    let request = expect_request(
        validate_instance_create_request(&[], &[], &[]),
        "an empty request must validate without driver capabilities",
    );
    assert!(
        enabled_names(&request).is_empty(),
        "an empty request must enable nothing"
    );

    let request = expect_request(
        validate_instance_create_request(&[], &[], &[c"VK_KHR_surface"]),
        "unused driver capabilities must not be required",
    );
    assert!(
        enabled_names(&request).is_empty(),
        "driver capabilities alone must not be enabled"
    );
}

#[test]
fn every_wine_client_instance_extension_is_accepted_when_advertised() {
    for extension_name in WINE_CLIENT_INSTANCE_EXTENSIONS {
        let request = expect_request(
            validate_instance_create_request(&[], &[extension_name], &[extension_name]),
            &format!("{extension_name:?} must be accepted when the driver advertises it"),
        );
        assert_eq!(
            enabled_names(&request),
            vec![extension_name],
            "only the requested extension may be enabled"
        );
    }
}

#[test]
fn every_wine_client_instance_extension_requires_driver_advertisement() {
    for extension_name in WINE_CLIENT_INSTANCE_EXTENSIONS {
        assert_eq!(
            validate_instance_create_request(&[], &[extension_name], &[]),
            Err(VK_ERROR_EXTENSION_NOT_PRESENT),
            "{extension_name:?} must be rejected without driver support"
        );
    }
}

#[test]
fn names_outside_wine_client_allowlist_are_rejected_even_when_advertised() {
    let rejected_names = [
        c"VK_KHR_xcb_surface",
        c"VK_KHR_xlib_surface",
        c"VK_KHR_wayland_surface",
        c"VK_EXT_headless_surface",
        c"VK_KHR_swapchain",
        c"VK_UNKNOWN_extension",
        c"vk_ext_debug_utils",
        c"VK_EXT_debug_utils_extra",
        c"",
    ];
    for extension_name in rejected_names {
        assert_eq!(
            validate_instance_create_request(&[], &[extension_name], &[extension_name]),
            Err(VK_ERROR_EXTENSION_NOT_PRESENT),
            "{extension_name:?} must not pass the Wine client allowlist"
        );
    }
}

#[test]
fn matching_is_exact_byte_comparison() {
    assert_eq!(
        validate_instance_create_request(&[], &[c"VK_EXT_debug_utils"], &[c"VK_EXT_debug_util"],),
        Err(VK_ERROR_EXTENSION_NOT_PRESENT),
        "a truncated driver capability must not match"
    );
}

#[test]
fn enabled_names_follow_wine_declaration_order_not_request_order() {
    let requested = [c"VK_KHR_surface", c"VK_EXT_debug_utils"];
    let request = expect_request(
        validate_instance_create_request(&[], &requested, &requested),
        "both advertised extensions must validate",
    );
    assert_eq!(
        enabled_names(&request),
        vec![c"VK_EXT_debug_utils", c"VK_KHR_surface"],
        "output must use Wine's client declaration order"
    );
}

#[test]
fn duplicate_requests_enable_each_extension_once() {
    let requested = [
        c"VK_KHR_surface",
        c"VK_KHR_surface",
        c"VK_EXT_debug_utils",
        c"VK_KHR_surface",
    ];
    let request = expect_request(
        validate_instance_create_request(
            &[],
            &requested,
            &[c"VK_KHR_surface", c"VK_EXT_debug_utils"],
        ),
        "duplicate requests must validate",
    );
    assert_eq!(
        enabled_names(&request),
        vec![c"VK_EXT_debug_utils", c"VK_KHR_surface"],
        "a duplicate request must set the same single flag"
    );
}

#[test]
fn win32_surface_is_retained_as_a_client_flag_when_requested() {
    let request = expect_request(
        validate_instance_create_request(
            &[],
            &[c"VK_KHR_win32_surface"],
            &[c"VK_KHR_win32_surface"],
        ),
        "the Win32 surface must validate when requested and advertised",
    );
    assert_eq!(
        enabled_names(&request),
        vec![c"VK_KHR_win32_surface"],
        "the Win32 surface must not be dropped or renamed"
    );
}

#[test]
fn explicit_layers_are_rejected_after_valid_extensions() {
    assert_eq!(
        validate_instance_create_request(
            &[c"VK_LAYER_KHRONOS_validation"],
            &[c"VK_KHR_surface"],
            &[c"VK_KHR_surface"],
        ),
        Err(VK_ERROR_LAYER_NOT_PRESENT),
        "any nonempty layer list must return VK_ERROR_LAYER_NOT_PRESENT"
    );
}

#[test]
fn empty_layer_name_is_still_a_layer_request() {
    assert_eq!(
        validate_instance_create_request(&[c""], &[], &[]),
        Err(VK_ERROR_LAYER_NOT_PRESENT),
        "a slice containing an empty layer name must be rejected"
    );
}

#[test]
fn extension_failure_takes_precedence_over_layer_failure() {
    assert_eq!(
        validate_instance_create_request(
            &[c"VK_LAYER_KHRONOS_validation"],
            &[c"VK_KHR_xlib_surface"],
            &[],
        ),
        Err(VK_ERROR_EXTENSION_NOT_PRESENT),
        "loader extension validation must run before the layer rejection"
    );
}

#[test]
fn one_unsupported_extension_rejects_the_whole_request() {
    assert_eq!(
        validate_instance_create_request(
            &[],
            &[c"VK_KHR_surface", c"VK_KHR_xcb_surface"],
            &[c"VK_KHR_surface"],
        ),
        Err(VK_ERROR_EXTENSION_NOT_PRESENT),
        "a single unsupported extension must reject the request"
    );
}
