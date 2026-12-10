//! Public API cases for Wine 11.22 loader.c:353-359 and 468-508.

use std::ffi::CStr;

use mpf_winevulkan::{
    ExtensionProperties, VK_ERROR_LAYER_NOT_PRESENT, VK_INCOMPLETE, VK_SUCCESS,
    enumerate_instance_extension_properties,
};

const fn property(extension_name: &CStr, spec_version: u32) -> ExtensionProperties<'_> {
    ExtensionProperties {
        extension_name,
        spec_version,
    }
}

#[test]
fn status_values_match_vulkan() {
    assert_eq!(VK_SUCCESS, 0, "complete enumeration must return VK_SUCCESS");
    assert_eq!(VK_INCOMPLETE, 5, "truncation must return VK_INCOMPLETE");
    assert_eq!(
        VK_ERROR_LAYER_NOT_PRESENT, -6,
        "layer rejection must retain the Vulkan error value"
    );
}

#[test]
fn every_wine_client_instance_extension_requires_driver_support() {
    // Independent oracle: include/wine/vulkan.h:23988-24005.
    let allowed_names = [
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
    let sentinel = property(c"untouched", 0xdead_beef);

    for extension_name in allowed_names {
        let host = [property(extension_name, u32::MAX)];
        let driver = [extension_name];
        let mut output = [sentinel; 3];
        let mut count = output.len();
        let expected_count = if extension_name == c"VK_KHR_win32_surface" {
            2
        } else {
            1
        };
        assert_eq!(
            enumerate_instance_extension_properties(
                None,
                &host,
                &driver,
                &mut count,
                Some(&mut output),
            ),
            VK_SUCCESS,
            "the Wine client extension {extension_name:?} must be accepted"
        );
        assert_eq!(
            count, expected_count,
            "unexpected count for {extension_name:?}"
        );
        assert_eq!(output[0], host[0], "the host version must not be clamped");
        if expected_count == 2 {
            assert_eq!(
                output[1],
                property(c"VK_KHR_win32_surface", 6),
                "Wine must append its own Win32 surface property"
            );
        }
        assert_eq!(
            output[expected_count], sentinel,
            "unused output must survive"
        );

        let mut disabled_output = [sentinel; 2];
        let mut disabled_count = disabled_output.len();
        assert_eq!(
            enumerate_instance_extension_properties(
                None,
                &host,
                &[],
                &mut disabled_count,
                Some(&mut disabled_output),
            ),
            VK_SUCCESS,
            "a disabled capability must simply be filtered"
        );
        assert_eq!(disabled_count, 0, "{extension_name:?} needs driver support");
        assert_eq!(disabled_output, [sentinel; 2], "filtering must not write");
    }
}

#[test]
fn count_then_fill_intersects_capabilities_and_preserves_host_order() {
    let host = [
        property(c"VK_EXT_debug_utils", u32::MAX),
        property(c"VK_KHR_xlib_surface", 6),
        property(c"VK_EXT_debug_report", 0),
        property(c"VK_KHR_surface", 25),
        property(c"VK_KHR_swapchain", 70),
    ];
    let driver = [
        c"VK_KHR_surface",
        c"VK_KHR_xlib_surface",
        c"VK_KHR_swapchain",
        c"VK_KHR_win32_surface",
        c"VK_EXT_debug_utils",
        c"VK_KHR_get_surface_capabilities2",
    ];
    let expected = [host[0], host[3], property(c"VK_KHR_win32_surface", 6)];

    for initial_count in [0, 1, usize::MAX] {
        let mut count = initial_count;
        assert_eq!(
            enumerate_instance_extension_properties(None, &host, &driver, &mut count, None),
            VK_SUCCESS,
            "a count query must not be limited by the input count"
        );
        assert_eq!(
            count,
            expected.len(),
            "only visible properties must be counted"
        );
        let mut output = vec![property(c"sentinel", 91); count];
        assert_eq!(
            enumerate_instance_extension_properties(
                None,
                &host,
                &driver,
                &mut count,
                Some(&mut output),
            ),
            VK_SUCCESS,
            "the count-then-fill sequence must succeed"
        );
        assert_eq!(
            count,
            expected.len(),
            "the fill must report the count written"
        );
        assert_eq!(
            output, expected,
            "host order and versions must be preserved"
        );
    }
}

#[test]
fn every_capacity_boundary_reports_written_count_and_preserves_output_tail() {
    let host = [
        property(c"VK_EXT_debug_utils", 2),
        property(c"VK_KHR_wayland_surface", 6),
        property(c"VK_KHR_surface", 25),
    ];
    let driver = [
        c"VK_EXT_debug_utils",
        c"VK_KHR_surface",
        c"VK_KHR_win32_surface",
    ];
    let expected = [host[0], host[2], property(c"VK_KHR_win32_surface", 6)];
    let sentinel = property(c"untouched", 123);

    for output_length in 0..=5 {
        for requested_count in [0, 1, 2, 3, 4, usize::MAX] {
            let mut output = vec![sentinel; output_length];
            let mut count = requested_count;
            let copied = expected.len().min(requested_count).min(output_length);
            let expected_result = if copied < expected.len() {
                VK_INCOMPLETE
            } else {
                VK_SUCCESS
            };
            assert_eq!(
                enumerate_instance_extension_properties(
                    None,
                    &host,
                    &driver,
                    &mut count,
                    Some(&mut output),
                ),
                expected_result,
                "wrong status for slice length {output_length}, count {requested_count}"
            );
            assert_eq!(
                count, copied,
                "count must report writes, not available entries"
            );
            assert_eq!(output[..copied], expected[..copied], "wrong output prefix");
            assert!(
                output[copied..].iter().all(|entry| *entry == sentinel),
                "entries outside the written prefix must not be changed"
            );
        }
    }
}

#[test]
fn empty_or_fully_filtered_lists_succeed_even_with_zero_capacity() {
    let host = [
        property(c"VK_KHR_xcb_surface", 6),
        property(c"VK_EXT_debug_utils", 2),
    ];
    let driver = [c"VK_KHR_xcb_surface", c"VK_KHR_surface"];
    let sentinel = property(c"untouched", 19);

    for host_properties in [&[][..], &host[..]] {
        let mut query_count = usize::MAX;
        assert_eq!(
            enumerate_instance_extension_properties(
                None,
                host_properties,
                &driver,
                &mut query_count,
                None,
            ),
            VK_SUCCESS,
            "empty visible lists must have successful count queries"
        );
        assert_eq!(
            query_count, 0,
            "unsupported and absent host names must not appear"
        );
        for requested_count in [0, 1, usize::MAX] {
            let mut count = requested_count;
            let mut output = [sentinel];
            assert_eq!(
                enumerate_instance_extension_properties(
                    None,
                    host_properties,
                    &driver,
                    &mut count,
                    Some(&mut output),
                ),
                VK_SUCCESS,
                "a zero-length visible list cannot be incomplete"
            );
            assert_eq!(count, 0, "no visible properties means no writes");
            assert_eq!(
                output,
                [sentinel],
                "empty results must not overwrite output"
            );
        }
    }
}

#[test]
fn win32_surface_is_synthesized_without_a_host_surface_property() {
    let driver = [c"VK_KHR_win32_surface", c"VK_KHR_surface"];
    let mut count = 0;
    assert_eq!(
        enumerate_instance_extension_properties(None, &[], &driver, &mut count, None),
        VK_SUCCESS,
        "driver Win32 support must be counted even for an empty host list"
    );
    assert_eq!(count, 1, "only Win32 surface may be synthesized");
    let mut output = [property(c"untouched", 0)];
    assert_eq!(
        enumerate_instance_extension_properties(None, &[], &driver, &mut count, Some(&mut output)),
        VK_SUCCESS,
        "the synthetic property must fit the reported count"
    );
    assert_eq!(
        count, 1,
        "the synthesized property must be reported as written"
    );
    assert_eq!(
        output,
        [property(c"VK_KHR_win32_surface", 6)],
        "Wine's Win32 surface version must be 6"
    );
}

#[test]
fn duplicates_are_preserved_and_win32_is_appended_only_once() {
    let host = [
        property(c"VK_EXT_debug_report", 0),
        property(c"VK_EXT_debug_report", 9),
        property(c"VK_KHR_win32_surface", 101),
    ];
    let driver = [
        c"VK_EXT_debug_report",
        c"VK_EXT_debug_report",
        c"VK_KHR_win32_surface",
        c"VK_KHR_win32_surface",
    ];
    let sentinel = property(c"untouched", 22);
    let mut output = [sentinel; 5];
    let mut count = output.len();
    assert_eq!(
        enumerate_instance_extension_properties(None, &host, &driver, &mut count, None),
        VK_SUCCESS,
        "the count query must include all host duplicates and the appended property"
    );
    assert_eq!(
        count, 4,
        "duplicate driver capabilities must not duplicate results"
    );
    count = output.len();
    assert_eq!(
        enumerate_instance_extension_properties(
            None,
            &host,
            &driver,
            &mut count,
            Some(&mut output)
        ),
        VK_SUCCESS,
        "host duplicates and the Wine Win32 property must fit"
    );
    assert_eq!(count, 4, "duplicates must not be collapsed");
    assert_eq!(
        output,
        [
            host[0],
            host[1],
            host[2],
            property(c"VK_KHR_win32_surface", 6),
            sentinel
        ],
        "native Win32 properties must not replace Wine's appended property"
    );
}

#[test]
fn driver_names_cannot_bypass_the_exact_wine_client_allowlist() {
    // The xcb/xlib exclusions are also asserted by Wine's vulkan-1/tests/vulkan.c:391-408.
    let rejected_names = [
        c"VK_KHR_xcb_surface",
        c"VK_KHR_xlib_surface",
        c"VK_KHR_wayland_surface",
        c"VK_EXT_headless_surface",
        c"VK_EXT_metal_surface",
        c"VK_MVK_macos_surface",
        c"VK_KHR_swapchain",
        c"VK_UNKNOWN_extension",
        c"vk_ext_debug_utils",
        c"VK_EXT_debug_utils_extra",
        c"VK_EXT_debug_util",
        c"VK_EXT_debug_utils\xff",
        c"",
    ];
    let host: Vec<_> = rejected_names
        .iter()
        .map(|extension_name| property(extension_name, 1))
        .collect();
    let sentinel = property(c"untouched", 50);
    let mut output = [sentinel; 2];
    let mut count = output.len();
    assert_eq!(
        enumerate_instance_extension_properties(None, &host, &rejected_names, &mut count, None),
        VK_SUCCESS,
        "unknown driver-advertised names must be filtered, not treated as errors"
    );
    assert_eq!(
        count, 0,
        "the allowlist must use exact case-sensitive C-string bytes"
    );
    count = output.len();
    assert_eq!(
        enumerate_instance_extension_properties(
            None,
            &host,
            &rejected_names,
            &mut count,
            Some(&mut output),
        ),
        VK_SUCCESS,
        "a fully rejected list must enumerate successfully"
    );
    assert_eq!(count, 0, "rejected names must not be copied");
    assert_eq!(
        output, [sentinel; 2],
        "rejected names must leave output untouched"
    );
}

#[test]
fn every_non_null_layer_rejects_before_touching_count_or_properties() {
    let host = [property(c"VK_KHR_surface", 25)];
    let driver = [c"VK_KHR_surface", c"VK_KHR_win32_surface"];
    let sentinel = property(c"untouched", 73);

    for layer_name in [c"VK_LAYER_KHRONOS_validation", c"", c"\xff"] {
        let mut query_count = usize::MAX;
        assert_eq!(
            enumerate_instance_extension_properties(
                Some(layer_name),
                &host,
                &driver,
                &mut query_count,
                None,
            ),
            VK_ERROR_LAYER_NOT_PRESENT,
            "a non-null layer must be rejected during count queries"
        );
        assert_eq!(
            query_count,
            usize::MAX,
            "layer rejection must preserve count"
        );
        let mut output_count = 1;
        let mut output = [sentinel; 2];
        assert_eq!(
            enumerate_instance_extension_properties(
                Some(layer_name),
                &host,
                &driver,
                &mut output_count,
                Some(&mut output),
            ),
            VK_ERROR_LAYER_NOT_PRESENT,
            "a non-null layer must be rejected during output queries"
        );
        assert_eq!(
            output_count, 1,
            "layer rejection must preserve the input capacity"
        );
        assert_eq!(
            output, [sentinel; 2],
            "layer rejection must preserve all output"
        );
    }
}
