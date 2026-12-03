//! Source-derived boundary checks; these are not live oracle observations.

use mpf_mf3216::{dll_main, export_stub, unimplemented_stub, DllMainOutcome, STUB_EXPORTS};

#[test]
fn exports_match_the_spec_in_order() {
    assert_eq!(
        STUB_EXPORTS,
        ["ConvertEmfToWmf", "Mf3216DllInitialize"],
        "the export list must match mf3216.spec"
    );
}

#[test]
fn stub_preserves_unusual_input_names() {
    let long_name = "λ".repeat(4096);
    for (module, function) in [("", ""), ("custom.dll", long_name.as_str())] {
        let exception = unimplemented_stub(module, function);
        assert_eq!(
            (exception.module, exception.function),
            (module, function),
            "the stub must preserve both input names"
        );
    }
}

#[test]
fn export_stub_does_not_validate_names() {
    for function in ["", "convertemftowmf", "NotAnExport"] {
        let exception = export_stub(function);
        assert_eq!(
            exception.function, function,
            "the stub model must preserve even non-export names"
        );
    }
}

#[test]
fn dll_main_only_disables_thread_notifications_for_attach() {
    for reason in [0, 1, 2, 3, 4, u32::MAX] {
        assert_eq!(
            dll_main(reason),
            DllMainOutcome {
                ret: true,
                disable_thread_library_calls: reason == 1,
            },
            "DllMain must return TRUE and disable notifications only on process attach: {reason}"
        );
    }
}
