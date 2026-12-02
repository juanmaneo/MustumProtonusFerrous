//! Public-API checks for avicap32_main.c lifecycle and avicap32.spec declarations.

use super::*;
use std::cell::RefCell;

struct FakeHost {
    register: Result<(), u32>,
    unregister: Result<(), u32>,
    calls: RefCell<Vec<String>>,
}

impl WindowHost for FakeHost {
    fn register_class(&self, class: &WindowClass, instance: usize) -> Result<(), u32> {
        assert_eq!(*class, AVICAP_WINDOW_CLASS);
        self.calls
            .borrow_mut()
            .push(format!("register {} {instance:#x}", class.name));
        self.register
    }
    fn unregister_class(&self, name: &str, instance: usize) -> Result<(), u32> {
        self.calls
            .borrow_mut()
            .push(format!("unregister {name} {instance:#x}"));
        self.unregister
    }
    fn create_window(&self, _: &CaptureWindowRequest) -> Hwnd {
        0
    }
}

fn module(register: Result<(), u32>, unregister: Result<(), u32>) -> AvicapModule<FakeHost> {
    AvicapModule::new(FakeHost {
        register,
        unregister,
        calls: RefCell::new(Vec::new()),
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
fn attach_registers_before_storing_instance_and_detach_uses_stored_instance() {
    let mut dll = module(Ok(()), Ok(()));
    assert_eq!(dll.instance(), 0);
    assert!(dll.dll_main(0x10000000, DLL_PROCESS_ATTACH, false));
    assert_eq!(dll.instance(), 0x10000000);
    assert_eq!(
        *dll.host().calls.borrow(),
        ["register wine_avicap_class 0x0"]
    );
    assert!(dll.dll_main(0xdeadbeef, DLL_PROCESS_DETACH, false));
    assert_eq!(
        *dll.host().calls.borrow(),
        [
            "register wine_avicap_class 0x0",
            "unregister wine_avicap_class 0x10000000",
        ]
    );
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
fn detach_at_process_termination_skips_unregistration() {
    let mut dll = module(Ok(()), Err(1412));
    assert!(dll.dll_main(7, DLL_PROCESS_ATTACH, false));
    dll.host().calls.borrow_mut().clear();
    assert!(dll.dll_main(7, DLL_PROCESS_DETACH, true));
    assert!(dll.host().calls.borrow().is_empty());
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
