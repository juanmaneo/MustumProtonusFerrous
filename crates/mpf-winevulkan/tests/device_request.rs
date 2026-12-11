//! Public API cases for Wine 11.22 `vkCreateDevice` extension validation.

use std::ffi::CStr;

use mpf_winevulkan::{
    VK_ERROR_EXTENSION_NOT_PRESENT, ValidatedDeviceRequest, validate_device_create_request,
};

fn enabled_names(request: &ValidatedDeviceRequest) -> Vec<&'static CStr> {
    request.enabled_extensions().collect()
}

fn expect_request(
    result: Result<ValidatedDeviceRequest, i32>,
    message: &str,
) -> ValidatedDeviceRequest {
    result.expect(message)
}

#[test]
fn empty_request_succeeds_without_physical_device_capabilities() {
    let request = expect_request(
        validate_device_create_request(&[], &[]),
        "an empty request must validate without device capabilities",
    );
    assert!(enabled_names(&request).is_empty());
}

#[test]
fn wine_client_device_extensions_require_selected_device_support() {
    let wine_client_extensions = [
        c"VK_AMD_anti_lag",
        c"VK_KHR_swapchain",
        c"VK_KHR_external_memory_win32",
    ];

    for extension_name in wine_client_extensions {
        let request = expect_request(
            validate_device_create_request(&[extension_name], &[extension_name]),
            &format!("{extension_name:?} must validate when selected device advertises it"),
        );
        assert_eq!(
            enabled_names(&request),
            vec![extension_name],
            "only the requested extension may be enabled",
        );
        assert_eq!(
            validate_device_create_request(&[extension_name], &[]),
            Err(VK_ERROR_EXTENSION_NOT_PRESENT),
            "{extension_name:?} must require selected-device support",
        );
    }
}

#[test]
fn extensions_outside_wine_client_allowlist_are_rejected_even_if_device_supports_them() {
    let excluded_extensions = [
        c"VK_EXT_external_memory_dma_buf",
        c"VK_UNKNOWN_extension",
        c"vk_khr_swapchain",
        c"VK_KHR_swapchain_extra",
        c"",
    ];

    for extension_name in excluded_extensions {
        assert_eq!(
            validate_device_create_request(&[extension_name], &[extension_name]),
            Err(VK_ERROR_EXTENSION_NOT_PRESENT),
            "{extension_name:?} must not pass Wine's client allowlist",
        );
    }
}

#[test]
fn matching_uses_exact_c_string_bytes() {
    assert_eq!(
        validate_device_create_request(&[c"VK_KHR_swapchain"], &[c"VK_KHR_swapchai"]),
        Err(VK_ERROR_EXTENSION_NOT_PRESENT),
        "a truncated physical-device capability must not match",
    );
}

#[test]
fn enabled_extensions_follow_wine_declaration_order_not_request_order() {
    let requested = [c"VK_KHR_swapchain", c"VK_AMD_anti_lag"];
    let request = expect_request(
        validate_device_create_request(&requested, &requested),
        "both supported Wine client extensions must validate",
    );
    assert_eq!(
        enabled_names(&request),
        vec![c"VK_AMD_anti_lag", c"VK_KHR_swapchain"],
        "output must use Wine's client declaration order",
    );
}

#[test]
fn duplicate_requests_enable_each_extension_once() {
    let requested = [
        c"VK_KHR_swapchain",
        c"VK_KHR_swapchain",
        c"VK_AMD_anti_lag",
        c"VK_KHR_swapchain",
    ];
    let request = expect_request(
        validate_device_create_request(&requested, &[c"VK_KHR_swapchain", c"VK_AMD_anti_lag"]),
        "duplicate requests must validate",
    );
    assert_eq!(
        enabled_names(&request),
        vec![c"VK_AMD_anti_lag", c"VK_KHR_swapchain"],
        "duplicates must collapse to one enabled name",
    );
}

#[test]
fn one_unsupported_extension_rejects_the_whole_request() {
    assert_eq!(
        validate_device_create_request(
            &[c"VK_KHR_swapchain", c"VK_EXT_external_memory_dma_buf"],
            &[c"VK_KHR_swapchain", c"VK_EXT_external_memory_dma_buf"],
        ),
        Err(VK_ERROR_EXTENSION_NOT_PRESENT),
        "a single unallowlisted extension must reject the complete request",
    );
}
