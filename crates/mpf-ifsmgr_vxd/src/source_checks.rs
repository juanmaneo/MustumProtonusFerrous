use super::*;

fn ignore_interrupt(_: u8, _: &mut InterruptContext) {}

#[test]
fn spec_declares_the_device_io_control_export() {
    // Source-derived from the sole @ stdcall entry in ifsmgr.vxd.spec.
    assert_eq!(EXPORTS, ["DeviceIoControl"]);
}

#[test]
fn request_layout_matches_the_c_structure() {
    // struct win32apireq has eight DWORDs followed by two WORDs in ifsmgr.c.
    assert_eq!(core::mem::size_of::<Win32ApiRequest>(), 36);
}

#[test]
fn request_conversion_uses_registers_and_sets_integer_control_flags() {
    // Mirrors win32apieq_2_CONTEXT: zero context, set flags, then copy eax..ebp;
    // proid, error, and pad are explicitly ignored in the C helper.
    let request = Win32ApiRequest {
        proid: 0xdead_beef,
        eax: 1,
        ebx: 2,
        ecx: 3,
        edx: 4,
        esi: 5,
        edi: 6,
        ebp: 7,
        error: 0x1234,
        pad: 0xabcd,
    };

    assert_eq!(
        request_to_context(&request),
        InterruptContext {
            context_flags: CONTEXT_INTEGER_CONTROL,
            eax: 1,
            ebx: 2,
            ecx: 3,
            edx: 4,
            esi: 5,
            edi: 6,
            ebp: 7,
        }
    );
    assert_eq!(CONTEXT_INTEGER_CONTROL, 0x0001_0003);
}

#[test]
fn response_conversion_copies_registers_and_zeroes_ignored_fields() {
    // Mirrors CONTEXT_2_win32apieq: memset the output request, then copy eax..ebp.
    let context = InterruptContext {
        context_flags: CONTEXT_INTEGER_CONTROL,
        eax: 0x11,
        ebx: 0x22,
        ecx: 0x33,
        edx: 0x44,
        esi: 0x55,
        edi: 0x66,
        ebp: 0x77,
    };

    assert_eq!(
        context_to_request(&context),
        Win32ApiRequest {
            proid: 0,
            eax: 0x11,
            ebx: 0x22,
            ecx: 0x33,
            edx: 0x44,
            esi: 0x55,
            edi: 0x66,
            ebp: 0x77,
            error: 0,
            pad: 0,
        }
    );
}

#[test]
fn same_handler_covers_supported_and_unsupported_control_paths() {
    let input = Win32ApiRequest::default();

    assert!(device_io_control(IFS_IOCTL_21, &input, ignore_interrupt).is_some());
    assert!(device_io_control(IFS_IOCTL_2F, &input, ignore_interrupt).is_some());
    assert!(device_io_control(0, &input, ignore_interrupt).is_none());
}

#[test]
fn control_21_invokes_interrupt_21_and_returns_modified_registers() {
    let input = Win32ApiRequest {
        eax: 0x1234,
        ebx: 0x5678,
        ..Win32ApiRequest::default()
    };
    let mut called = false;

    let output = device_io_control(IFS_IOCTL_21, &input, |interrupt, context| {
        called = true;
        assert_eq!(interrupt, 0x21);
        assert_eq!(context.eax, 0x1234);
        assert_eq!(context.ebx, 0x5678);
        context.eax = 0x9abc;
        context.ebx = 0xdef0;
    });

    assert!(called);
    let output = output.expect("IFS_IOCTL_21 returns TRUE");
    assert_eq!(output.eax, 0x9abc);
    assert_eq!(output.ebx, 0xdef0);
    assert_eq!(output.proid, 0);
    assert_eq!(output.error, 0);
    assert_eq!(output.pad, 0);
}

#[test]
fn control_2f_invokes_interrupt_2f() {
    let input = Win32ApiRequest::default();
    let output = device_io_control(IFS_IOCTL_2F, &input, |interrupt, _| {
        assert_eq!(interrupt, 0x2f);
    });

    assert_eq!(output, Some(Win32ApiRequest::default()));
}

#[test]
fn both_dispatches_round_trip_all_registers_and_zero_request_metadata() {
    let input = Win32ApiRequest {
        proid: 0xdead_beef,
        eax: 0x8000_0001,
        ebx: 0xffff_fffe,
        ecx: 0x1234_5678,
        edx: 0x8765_4321,
        esi: 0xaaaa_5555,
        edi: 0x5555_aaaa,
        ebp: 0xfeed_cafe,
        error: 0x1234,
        pad: 0xabcd,
    };
    let changed = InterruptContext {
        context_flags: 0,
        eax: 0xffff_ffff,
        ebx: 0x8000_0000,
        ecx: 0x0102_0304,
        edx: 0xa0b0_c0d0,
        esi: 0x0bad_f00d,
        edi: 0xc001_d00d,
        ebp: 0x7fff_ffff,
    };

    for (control_code, expected_interrupt) in [(IFS_IOCTL_21, 0x21), (IFS_IOCTL_2F, 0x2f)] {
        let output = device_io_control(control_code, &input, |interrupt, context| {
            assert_eq!(interrupt, expected_interrupt);
            assert_eq!(context.context_flags, CONTEXT_INTEGER_CONTROL);
            assert_eq!(context.eax, input.eax);
            assert_eq!(context.ebx, input.ebx);
            assert_eq!(context.ecx, input.ecx);
            assert_eq!(context.edx, input.edx);
            assert_eq!(context.esi, input.esi);
            assert_eq!(context.edi, input.edi);
            assert_eq!(context.ebp, input.ebp);
            *context = changed;
        });

        assert_eq!(
            output,
            Some(Win32ApiRequest {
                proid: 0,
                eax: changed.eax,
                ebx: changed.ebx,
                ecx: changed.ecx,
                edx: changed.edx,
                esi: changed.esi,
                edi: changed.edi,
                ebp: changed.ebp,
                error: 0,
                pad: 0,
            })
        );
    }
}

#[test]
fn unimplemented_and_unknown_controls_return_false_without_dispatch() {
    for (code, supported) in [
        (IFS_IOCTL_21, true),
        (IFS_IOCTL_GET_RES, false),
        (IFS_IOCTL_GET_NETPRO_NAME_A, false),
        (0, false),
        (u32::MAX, false),
    ] {
        let mut dispatched = false;
        let output = device_io_control(code, &Win32ApiRequest::default(), |_, _| {
            dispatched = true;
        });
        assert_eq!(dispatched, supported, "dispatch for control code {code}");
        assert_eq!(output.is_some(), supported, "control code {code}");
    }
}

#[test]
fn failed_controls_leave_the_callers_output_untouched() {
    // In ifsmgr.c, codes 102, 103, and the default case return FALSE before
    // assigning pOut. Model that visible result without claiming pointer checks.
    let sentinel = Win32ApiRequest {
        proid: 0xdead_beef,
        eax: 0x1111_2222,
        ebx: 0x3333_4444,
        error: 0x55aa,
        pad: 0xaa55,
        ..Win32ApiRequest::default()
    };

    for code in [IFS_IOCTL_GET_RES, IFS_IOCTL_GET_NETPRO_NAME_A, 0, u32::MAX] {
        let mut output = sentinel;
        let mut dispatched = false;
        let succeeded =
            device_io_control_into(code, &Win32ApiRequest::default(), &mut output, |_, _| {
                dispatched = true
            });

        assert!(!succeeded, "control code {code}");
        assert!(!dispatched, "control code {code}");
        assert_eq!(output, sentinel, "control code {code}");
    }
}

#[test]
fn successful_control_writes_the_converted_context_to_output() {
    let input = Win32ApiRequest {
        eax: 0x1234,
        ebx: 0x5678,
        ..Win32ApiRequest::default()
    };
    let mut output = Win32ApiRequest {
        proid: 0xdead_beef,
        error: 0xabcd,
        pad: 0x1234,
        ..Win32ApiRequest::default()
    };

    let succeeded =
        device_io_control_into(IFS_IOCTL_2F, &input, &mut output, |interrupt, context| {
            assert_eq!(interrupt, 0x2f);
            context.eax = 0x9abc;
        });

    assert!(succeeded);
    assert_eq!(output.eax, 0x9abc);
    assert_eq!(output.ebx, input.ebx);
    assert_eq!(output.proid, 0);
    assert_eq!(output.error, 0);
    assert_eq!(output.pad, 0);
}
