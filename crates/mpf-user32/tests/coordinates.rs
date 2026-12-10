//! Public API cases based on Wine 11.22 `dlls/user32/tests/win.c:test_map_points`
//! and `dlls/win32u/window.c:get_windows_offset,map_window_points`.

use mpf_user32::{
    create_window_ex_w, destroy_window, get_client_rect, get_desktop_window, map_window_points,
    register_class_w, CoordinateError, Hwnd, Point, Rect,
};
use std::{error::Error, io::ErrorKind};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn window_at(class: &str, x: i32, y: i32) -> Hwnd {
    assert_ne!(
        register_class_w(&wide(class)),
        0,
        "the coordinate test class should register"
    );
    let handle = create_window_ex_w(class, &wide("coordinates"), 0x8000_0000, x, y, 150, 150);
    assert_ne!(handle, 0, "the borderless test window should be created");
    handle
}

#[test]
fn client_to_screen_uses_the_stored_window_origin() {
    let window = window_at("MapClientToScreen", 100, 200);
    let mut points = [Point { x: 100, y: 100 }];

    assert_eq!(
        map_window_points(window, 0, &mut points),
        Ok(0x00c8_0064),
        "the packed offset should be (100, 200)"
    );
    assert_eq!(
        points,
        [Point { x: 200, y: 300 }],
        "client coordinates should be offset into screen coordinates"
    );
    assert_eq!(
        get_client_rect(window),
        Some(Rect {
            left: 0,
            top: 0,
            right: 150,
            bottom: 150,
        }),
        "mapping must not change the window's client rectangle"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn screen_to_client_subtracts_the_window_origin() {
    let window = window_at("MapScreenToClient", 100, 200);
    let mut points = [Point { x: 100, y: 100 }];

    assert_eq!(
        map_window_points(0, window, &mut points),
        Ok(i32::from_le_bytes([0x9c, 0xff, 0x38, 0xff])),
        "negative offsets (-100, -200) should retain their low-word bit patterns"
    );
    assert_eq!(
        points,
        [Point { x: 0, y: -100 }],
        "points outside the client rectangle should still translate"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn maps_all_points_between_distinct_window_origins_and_back() {
    let source = window_at("MapBetweenSource", 100, 200);
    let destination = window_at("MapBetweenDestination", -30, 50);
    let original_points = [
        Point { x: 0, y: 0 },
        Point { x: -1, y: 5 },
        Point { x: 400, y: -500 },
    ];
    let mut points = original_points;

    assert_eq!(
        map_window_points(source, destination, &mut points),
        Ok(0x0096_0082),
        "mapping should subtract the destination origin from the source origin"
    );
    assert_eq!(
        points,
        [
            Point { x: 130, y: 150 },
            Point { x: 129, y: 155 },
            Point { x: 530, y: -350 },
        ],
        "every point should receive the full (130, 150) displacement"
    );
    assert_eq!(
        map_window_points(destination, source, &mut points),
        Ok(i32::from_le_bytes([0x7e, 0xff, 0x6a, 0xff])),
        "the reverse mapping should return (-130, -150)"
    );
    assert_eq!(
        points, original_points,
        "reverse mapping should recover every point"
    );
    assert!(
        destroy_window(source),
        "the source window should be destroyed"
    );
    assert!(
        destroy_window(destination),
        "the destination window should be destroyed"
    );
}

#[test]
fn empty_point_slice_still_queries_the_displacement() {
    let window = window_at("MapEmptyPoints", 100, 200);

    assert_eq!(
        map_window_points(window, 0, &mut []),
        Ok(0x00c8_0064),
        "zero points must still return the source-to-screen offset"
    );
    assert_eq!(
        map_window_points(0, window, &mut []),
        Ok(i32::from_le_bytes([0x9c, 0xff, 0x38, 0xff])),
        "zero points must still return the screen-to-destination offset"
    );
    assert_eq!(
        map_window_points(window, window, &mut []),
        Ok(0),
        "an empty identity mapping should succeed with a zero displacement"
    );
    assert_eq!(
        map_window_points(0, 0, &mut []),
        Ok(0),
        "an empty screen-to-screen mapping should succeed"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn zero_displacement_is_success_for_null_equal_and_coincident_windows() {
    let positioned = window_at("MapIdentityPositioned", -12, 37);
    let coincident = window_at("MapIdentityCoincident", -12, 37);
    let origin = window_at("MapIdentityOrigin", 0, 0);
    let original_points = [Point { x: 100, y: -100 }];

    for (source, destination) in [
        (0, 0),
        (positioned, positioned),
        (positioned, coincident),
        (origin, 0),
        (0, origin),
    ] {
        let mut points = original_points;
        assert_eq!(
            map_window_points(source, destination, &mut points),
            Ok(0),
            "a zero displacement from {source:#x} to {destination:#x} should succeed"
        );
        assert_eq!(
            points, original_points,
            "a zero displacement should preserve points"
        );
    }
    assert!(
        destroy_window(positioned),
        "the positioned window should be destroyed"
    );
    assert!(
        destroy_window(coincident),
        "the coincident window should be destroyed"
    );
    assert!(
        destroy_window(origin),
        "the origin window should be destroyed"
    );
}

#[test]
fn desktop_handle_and_null_both_denote_screen_coordinates() {
    let desktop = get_desktop_window();
    let window = window_at("MapDesktop", 100, 200);

    for (source, destination, expected_offset, expected_point) in [
        (desktop, 0, 0, Point { x: 3, y: 4 }),
        (0, desktop, 0, Point { x: 3, y: 4 }),
        (desktop, desktop, 0, Point { x: 3, y: 4 }),
        (window, desktop, 0x00c8_0064, Point { x: 103, y: 204 }),
        (
            desktop,
            window,
            i32::from_le_bytes([0x9c, 0xff, 0x38, 0xff]),
            Point { x: -97, y: -196 },
        ),
    ] {
        let mut points = [Point { x: 3, y: 4 }];
        assert_eq!(
            map_window_points(source, destination, &mut points),
            Ok(expected_offset),
            "the desktop should have the same origin as NULL screen space"
        );
        assert_eq!(
            points,
            [expected_point],
            "desktop mapping should translate the point"
        );
    }
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn two_nonmirrored_points_are_not_sorted_or_normalized() {
    let window = window_at("MapInvertedRectangle", 100, 200);
    let mut points = [Point { x: 30, y: 40 }, Point { x: 10, y: 20 }];

    assert_eq!(
        map_window_points(window, 0, &mut points),
        Ok(0x00c8_0064),
        "a two-point slice should use the ordinary non-mirrored displacement"
    );
    assert_eq!(
        points,
        [Point { x: 130, y: 240 }, Point { x: 110, y: 220 }],
        "mapping must preserve inverted rectangle corners and their order"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn packed_words_truncate_the_offset_but_not_point_translation() {
    let source = window_at("MapPackedSource", 32767, -32768);
    let destination = window_at("MapPackedDestination", -32768, 32767);
    let mut points = [Point { x: 7, y: 8 }];

    assert_eq!(
        map_window_points(source, destination, &mut points),
        Ok(0x0001_ffff),
        "offsets (65535, -65535) should be packed modulo 65536"
    );
    assert_eq!(
        points,
        [Point {
            x: 65542,
            y: -65527
        }],
        "points should receive the full 32-bit displacement, not signed packed words"
    );
    assert!(
        destroy_window(source),
        "the source window should be destroyed"
    );
    assert!(
        destroy_window(destination),
        "the destination window should be destroyed"
    );
}

#[test]
fn zero_packed_offset_does_not_skip_a_nonzero_translation() {
    let window = window_at("MapZeroPackedOffset", 65536, -65536);
    let mut points = [Point { x: 1, y: 2 }];

    assert_eq!(
        map_window_points(window, 0, &mut points),
        Ok(0),
        "zero low words should be a successful return value"
    );
    assert_eq!(
        points,
        [Point {
            x: 65537,
            y: -65534
        }],
        "a packed zero must not suppress the full-width displacement"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn point_arithmetic_preserves_win32_long_wrapping() {
    let window = window_at("MapWrappingPoints", 100, 200);
    let original_points = [Point {
        x: i32::MAX,
        y: i32::MAX,
    }];
    let mut points = original_points;

    assert_eq!(
        map_window_points(window, 0, &mut points),
        Ok(0x00c8_0064),
        "point overflow should not change the reported origin displacement"
    );
    assert_eq!(
        points,
        [Point {
            x: i32::MIN + 99,
            y: i32::MIN + 199
        }],
        "coordinate addition should wrap at 32 bits rather than panic or saturate"
    );
    assert_eq!(
        map_window_points(0, window, &mut points),
        Ok(i32::from_le_bytes([0x9c, 0xff, 0x38, 0xff])),
        "reverse translation should use the negative displacement"
    );
    assert_eq!(
        points, original_points,
        "wrapping translation should remain reversible"
    );
    assert!(
        destroy_window(window),
        "the test window should be destroyed"
    );
}

#[test]
fn invalid_handles_are_checked_source_first_without_mutating_points() {
    let live = window_at("MapInvalidLive", 100, 200);
    let destroyed = window_at("MapInvalidDestroyed", 5, 6);
    assert!(
        destroy_window(destroyed),
        "the stale handle should be destroyed first"
    );
    let original_points = [Point { x: 100, y: 100 }, Point { x: -50, y: -60 }];

    for (source, destination, invalid_handle) in [
        (destroyed, 0, destroyed),
        (destroyed, live, destroyed),
        (0, destroyed, destroyed),
        (live, destroyed, destroyed),
        (destroyed, destroyed, destroyed),
        (u64::MAX, 0, u64::MAX),
        (0, u64::MAX, u64::MAX),
        (u64::MAX, live, u64::MAX),
        (live, u64::MAX, u64::MAX),
        (u64::MAX, u64::MAX - 1, u64::MAX),
        (u64::MAX, destroyed, u64::MAX),
        (destroyed, u64::MAX, destroyed),
    ] {
        let mut points = original_points;
        assert_eq!(
            map_window_points(source, destination, &mut points),
            Err(CoordinateError::InvalidWindowHandle(invalid_handle)),
            "mapping {source:#x} to {destination:#x} should report the first invalid handle"
        );
        assert_eq!(
            points, original_points,
            "failure must leave every point unchanged"
        );
    }
    assert!(destroy_window(live), "the live window should be destroyed");
}

#[test]
fn empty_slice_and_identical_handles_do_not_bypass_validation() {
    let live = window_at("MapInvalidEmptyLive", 100, 200);
    let destroyed = window_at("MapInvalidEmptyDestroyed", 5, 6);
    assert!(
        destroy_window(destroyed),
        "the stale handle should be destroyed first"
    );

    for (source, destination, invalid_handle) in [
        (destroyed, destroyed, destroyed),
        (u64::MAX, u64::MAX, u64::MAX),
        (u64::MAX, live, u64::MAX),
        (live, u64::MAX, u64::MAX),
        (destroyed, 0, destroyed),
        (0, destroyed, destroyed),
    ] {
        assert_eq!(
            map_window_points(source, destination, &mut []),
            Err(CoordinateError::InvalidWindowHandle(invalid_handle)),
            "even an empty mapping must validate {source:#x} and {destination:#x}"
        );
    }
    assert!(destroy_window(live), "the live window should be destroyed");
}

#[test]
fn invalid_handle_error_preserves_wines_error_code_and_diagnostic() {
    let failure = map_window_points(0, u64::MAX, &mut [])
        .expect_err("an unknown destination should return a typed error");

    assert_eq!(
        failure.kind(),
        ErrorKind::InvalidInput,
        "a bad handle is invalid input"
    );
    assert_eq!(
        failure.raw_os_error(),
        1400,
        "Wine reports ERROR_INVALID_WINDOW_HANDLE"
    );
    assert_eq!(
        failure.to_string(),
        "invalid window handle 0xffffffffffffffff",
        "the diagnostic should retain the rejected handle"
    );
    assert!(
        failure.source().is_none(),
        "a rejected handle has no underlying OS error"
    );
}
