//! Public-API checks for avicap32_main.c lifecycle and avicap32.spec declarations.

use super::*;
use crate::test_host::{sample_args, RecordingHost};

fn module(register: Result<(), u32>, unregister: Result<(), u32>) -> AvicapModule<RecordingHost> {
    AvicapModule::new(RecordingHost {
        register,
        unregister,
        ..Default::default()
    })
}

#[test]
fn reason_codes_match_winnt() {
    assert_eq!(DLL_PROCESS_DETACH, 0);
    assert_eq!(DLL_PROCESS_ATTACH, 1);
    assert_eq!(DLL_THREAD_ATTACH, 2);
    assert_eq!(DLL_THREAD_DETACH, 3);
}

#[test]
fn attach_initializes_loader_state_in_wine_order() {
    let mut dll = module(Ok(()), Ok(()));
    assert_eq!(dll.instance(), 0);
    assert!(dll.dll_main(0x10000000, DLL_PROCESS_ATTACH, false));
    assert_eq!(dll.instance(), 0x10000000);
    assert_eq!(
        *dll.host().calls.borrow(),
        [
            "disable_thread_library_calls 0x10000000",
            "init_unix_call",
            "register wine_avicap_class 0x0",
        ]
    );
    assert!(dll.class_errors().is_empty());
}

#[test]
fn detach_uses_attached_instance_and_skips_cleanup_at_process_exit() {
    let mut dll = module(Ok(()), Ok(()));
    assert!(dll.dll_main(0x10000000, DLL_PROCESS_ATTACH, false));
    dll.host().calls.borrow_mut().clear();
    assert!(dll.dll_main(0xdeadbeef, DLL_PROCESS_DETACH, false));
    assert_eq!(
        *dll.host().calls.borrow(),
        ["unregister wine_avicap_class 0x10000000"]
    );
    dll.host().calls.borrow_mut().clear();
    assert!(dll.dll_main(0xdeadbeef, DLL_PROCESS_DETACH, true));
    assert!(dll.host().calls.borrow().is_empty());
    assert!(dll.class_errors().is_empty());
}

#[test]
fn registration_failure_is_recorded_but_dllmain_succeeds() {
    let mut dll = module(Err(87), Ok(()));
    assert!(dll.dll_main(7, DLL_PROCESS_ATTACH, true));
    assert_eq!(dll.instance(), 7);
    assert_eq!(dll.class_errors(), [ClassError::RegisterFailed(87)]);
    let mut dll = module(Err(ERROR_CLASS_ALREADY_EXISTS), Ok(()));
    assert!(dll.dll_main(7, DLL_PROCESS_ATTACH, false));
    assert!(dll.class_errors().is_empty());
}

#[test]
fn detach_tolerates_missing_class_and_records_other_errors_without_failing() {
    for (result, errors) in [
        (Err(1411), vec![]),
        (Err(1412), vec![ClassError::UnregisterFailed(1412)]),
    ] {
        let mut dll = module(Ok(()), result);
        assert!(dll.dll_main(7, DLL_PROCESS_ATTACH, false));
        assert!(dll.dll_main(7, DLL_PROCESS_DETACH, false));
        assert_eq!(dll.class_errors(), errors);
    }
}

#[test]
fn thread_and_unknown_notifications_do_nothing() {
    let mut dll = module(Err(87), Err(1412));
    for reason in [DLL_THREAD_ATTACH, DLL_THREAD_DETACH, 4, u32::MAX] {
        assert!(dll.dll_main(7, reason, false));
    }
    assert_eq!(dll.instance(), 0);
    assert!(dll.host().calls.borrow().is_empty());
    assert!(dll.class_errors().is_empty());
}

#[test]
fn module_window_creation_uses_the_attached_instance() {
    let mut dll = AvicapModule::new(RecordingHost {
        window_result: 0x77,
        ..Default::default()
    });
    assert_eq!(dll.create_capture_window_w(None, sample_args()), 0x77);
    assert!(dll.dll_main(0x20, DLL_PROCESS_ATTACH, false));
    assert_eq!(
        dll.create_capture_window_w(Some(&[65]), sample_args()),
        0x77
    );
    assert_eq!(
        dll.create_capture_window_a(Some(b"B\0"), sample_args()),
        Ok(0x77)
    );
    assert_eq!(
        dll.create_capture_window_a(Some(b"\xe9"), sample_args()),
        Err(WindowError::NonAsciiName)
    );
    let created = dll.host().created.borrow();
    assert_eq!(created.len(), 3);
    assert_eq!(created[0].instance, 0);
    assert_eq!(created[0].window_name, None);
    assert_eq!(created[1].instance, 0x20);
    assert_eq!(created[1].window_name, Some(vec![65]));
    assert_eq!(created[2].instance, 0x20);
    assert_eq!(created[2].window_name, Some(vec![66]));
}

#[test]
fn export_declarations_match_spec() {
    use ExportArg::*;
    assert_eq!(
        EXPORTS,
        [
            Export {
                name: "capCreateCaptureWindowA",
                args: &[Str, Long, Long, Long, Long, Long, Long, Long]
            },
            Export {
                name: "capCreateCaptureWindowW",
                args: &[WStr, Long, Long, Long, Long, Long, Long, Long]
            },
            Export {
                name: "capGetDriverDescriptionA",
                args: &[Long, Ptr, Long, Ptr, Long]
            },
            Export {
                name: "capGetDriverDescriptionW",
                args: &[Long, Ptr, Long, Ptr, Long]
            },
        ]
    );
}
