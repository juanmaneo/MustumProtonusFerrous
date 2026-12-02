//! Public-API checks derived from avicap32_main.c, not capture functionality inferred from names.

use super::*;
use std::cell::RefCell;

#[derive(Default)]
struct FakeHost {
    created: RefCell<Vec<CaptureWindowRequest>>,
    result: Hwnd,
}

impl WindowHost for FakeHost {
    fn register_class(&self, _: &WindowClass, _: usize) -> Result<(), u32> {
        Ok(())
    }
    fn unregister_class(&self, _: &str, _: usize) -> Result<(), u32> {
        Ok(())
    }
    fn create_window(&self, request: &CaptureWindowRequest) -> Hwnd {
        self.created.borrow_mut().push(request.clone());
        self.result
    }
}

fn args() -> CaptureWindowArgs {
    CaptureWindowArgs {
        style: 0x5000_0000,
        x: 1,
        y: -2,
        width: 640,
        height: 480,
        parent: 0xabc,
        id: 99,
    }
}

#[test]
fn class_definition_matches_wine() {
    assert_eq!(CLASS_NAME, "wine_avicap_class");
    assert_eq!(IDC_ARROW, 32512);
    assert_eq!(COLOR_BTNFACE, 15);
    assert_eq!(
        AVICAP_WINDOW_CLASS,
        WindowClass {
            name: "wine_avicap_class",
            cursor: 32512,
            background_brush: 16,
        }
    );
}

#[test]
fn only_capture_message_range_is_logged_as_unhandled() {
    assert_eq!(WM_CAP_START, 0x400);
    assert_eq!(WM_CAP_END, 1205);
    for msg in [WM_CAP_START, WM_CAP_START + 1, WM_CAP_END] {
        assert!(is_unhandled_capture_message(msg));
    }
    for msg in [0, WM_CAP_START - 1, WM_CAP_END + 1, u32::MAX] {
        assert!(!is_unhandled_capture_message(msg));
    }
}

#[test]
fn registration_tolerates_only_already_exists() {
    assert_eq!(ERROR_CLASS_ALREADY_EXISTS, 1410);
    assert_eq!(check_class_registration(Ok(())), Ok(()));
    assert_eq!(check_class_registration(Err(1410)), Ok(()));
    for code in [87, 1411] {
        assert_eq!(
            check_class_registration(Err(code)),
            Err(ClassError::RegisterFailed(code))
        );
    }
}

#[test]
fn unregistration_tolerates_only_does_not_exist() {
    assert_eq!(ERROR_CLASS_DOES_NOT_EXIST, 1411);
    assert_eq!(check_class_unregistration(Ok(())), Ok(()));
    assert_eq!(check_class_unregistration(Err(1411)), Ok(()));
    for code in [1410, 1412] {
        assert_eq!(
            check_class_unregistration(Err(code)),
            Err(ClassError::UnregisterFailed(code))
        );
    }
}

#[test]
fn wide_create_forwards_arguments_and_ignores_id() {
    let host = FakeHost {
        result: 0x1234,
        ..Default::default()
    };
    let name = [99, 97, 112, 0, 120];
    assert_eq!(
        cap_create_capture_window_w(&host, 0x10000000, Some(&name), args()),
        0x1234
    );
    assert_eq!(
        *host.created.borrow(),
        [CaptureWindowRequest {
            class_name: "wine_avicap_class",
            window_name: Some(vec![99, 97, 112]),
            style: 0x5000_0000,
            x: 1,
            y: -2,
            width: 640,
            height: 480,
            parent: 0xabc,
            instance: 0x10000000,
        }]
    );
    let mut different_id = args();
    different_id.id = -123;
    cap_create_capture_window_w(&host, 0x10000000, Some(&name), different_id);
    assert_eq!(host.created.borrow()[0], host.created.borrow()[1]);
}

#[test]
fn wide_names_preserve_utf16_and_distinguish_null_from_empty() {
    let host = FakeHost::default();
    for name in [None, Some(&[][..]), Some(&[0xd800, 0x00e9][..])] {
        assert_eq!(cap_create_capture_window_w(&host, 7, name, args()), 0);
    }
    let requests = host.created.borrow();
    assert_eq!(requests[0].window_name, None);
    assert_eq!(requests[1].window_name, Some(vec![]));
    assert_eq!(requests[2].window_name, Some(vec![0xd800, 0x00e9]));
}

#[test]
fn ansi_create_widens_before_nul_and_preserves_null() {
    let host = FakeHost {
        result: 9,
        ..Default::default()
    };
    assert_eq!(
        cap_create_capture_window_a(&host, 7, Some(b"cap\0\xff"), args()),
        Ok(9)
    );
    assert_eq!(cap_create_capture_window_a(&host, 7, None, args()), Ok(9));
    assert_eq!(
        cap_create_capture_window_a(&host, 7, Some(b""), args()),
        Ok(9)
    );
    let requests = host.created.borrow();
    assert_eq!(requests[0].window_name, Some(vec![99, 97, 112]));
    assert_eq!(requests[0].instance, 7);
    assert_eq!(requests[1].window_name, None);
    assert_eq!(requests[2].window_name, Some(vec![]));
}

#[test]
fn ansi_create_rejects_non_ascii_without_host_call() {
    let host = FakeHost::default();
    assert_eq!(
        cap_create_capture_window_a(&host, 7, Some(b"caf\xe9"), args()),
        Err(WindowError::NonAsciiName)
    );
    assert!(host.created.borrow().is_empty());
    assert_eq!(cap_create_capture_window_a(&host, 7, None, args()), Ok(0));
}
