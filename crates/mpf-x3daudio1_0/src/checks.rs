use super::*;

fn copy_entry(entry: &ExportEntry) -> ExportEntry {
    ExportEntry {
        ordinal: entry.ordinal,
        name: entry.name,
        calling_convention: entry.calling_convention,
        arch: entry.arch,
        arg_count: entry.arg_count,
        target: entry.target,
    }
}

#[test]
fn version_and_abi_constants_are_pinned() {
    assert!(std::hint::black_box(X3DAUDIO1_VER) == 0);
    assert!(std::hint::black_box(XAUDIO2_VER) == 0);
    assert!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE) == 20);
    assert!(std::hint::black_box(X3DAUDIO_SPEED_OF_SOUND) == 343.5);
    assert!(std::mem::size_of::<X3daudioHandle>() == 20);
    assert!(INITIALIZE_SYMBOL == "LEGACY_X3DAudioInitialize");

    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_MATRIX) == 0x0000_0001);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_DELAY) == 0x0000_0002);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_LPF_DIRECT) == 0x0000_0004);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_LPF_REVERB) == 0x0000_0008);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_REVERB) == 0x0000_0010);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_DOPPLER) == 0x0000_0020);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_EMITTER_ANGLE) == 0x0000_0040);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_ZEROCENTER) == 0x0001_0000);
    assert!(std::hint::black_box(X3DAUDIO_CALCULATE_REDIRECT_TO_LFE) == 0x0002_0000);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "x3daudio1_0.dll");
    assert!(EXPORTS.len() == 4);
    let expected = [
        (
            "_X3DAudioCalculate@20",
            Some("i386"),
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            "_X3DAudioInitialize@12",
            Some("i386"),
            3,
            "LEGACY_X3DAudioInitialize",
        ),
        (
            "X3DAudioCalculate",
            Some("!i386"),
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            "X3DAudioInitialize",
            Some("!i386"),
            3,
            "LEGACY_X3DAudioInitialize",
        ),
    ];
    for (entry, (name, arch, arg_count, target)) in EXPORTS.iter().zip(expected) {
        assert!(entry.ordinal.is_none());
        assert!(entry.name == name);
        assert!(entry.calling_convention == "stdcall");
        assert!(entry.arch == arch);
        assert!(entry.arg_count == arg_count);
        assert!(entry.target == target);
        assert!(find_by_name(name) == Some(entry));
    }
    assert!(find_by_name("X3DAudioMissing").is_none());

    let base = &EXPORTS[0];
    assert!(*base == copy_entry(base));
    assert!(
        *base
            != ExportEntry {
                ordinal: Some(1),
                ..copy_entry(base)
            }
    );
    assert!(
        *base
            != ExportEntry {
                name: "other",
                ..copy_entry(base)
            }
    );
    assert!(
        *base
            != ExportEntry {
                calling_convention: "cdecl",
                ..copy_entry(base)
            }
    );
    assert!(
        *base
            != ExportEntry {
                arch: None,
                ..copy_entry(base)
            }
    );
    assert!(
        *base
            != ExportEntry {
                arg_count: 3,
                ..copy_entry(base)
            }
    );
    assert!(
        *base
            != ExportEntry {
                target: "other",
                ..copy_entry(base)
            }
    );
}

#[test]
fn calling_convention_and_symbol_selection_follow_version() {
    assert!(calling_convention_for_version(0) == CallingConvention::Stdcall);
    assert!(calling_convention_for_version(1) == CallingConvention::Stdcall);
    assert!(calling_convention_for_version(2) == CallingConvention::Stdcall);
    assert!(calling_convention_for_version(3) == CallingConvention::Cdecl);
    assert!(calling_convention_for_version(7) == CallingConvention::Cdecl);
    assert!(CallingConvention::Stdcall != CallingConvention::Cdecl);
    assert!(module_calling_convention() == CallingConvention::Stdcall);

    assert!(calculate_symbol_for_version(0) == "LEGACY_X3DAudioCalculate");
    assert!(calculate_symbol_for_version(2) == "LEGACY_X3DAudioCalculate");
    assert!(calculate_symbol_for_version(3) == "X3DAudioCalculate");
    assert!(module_calculate_symbol() == "LEGACY_X3DAudioCalculate");
}

#[test]
fn thin_wrappers_forward_initialize_and_calculate_calls() {
    let handle: X3daudioHandle = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
    ];
    let other_handle: X3daudioHandle = [0; X3DAUDIO_HANDLE_BYTESIZE];

    let init = legacy_x3daudio_initialize(0x3, X3DAUDIO_SPEED_OF_SOUND, handle);
    assert!(
        init == ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3,
            speed_of_sound: X3DAUDIO_SPEED_OF_SOUND,
            handle,
        }
    );
    assert!(
        init != ForwardedCall::F3DAudioInitialize {
            chanmask: 0x4,
            speed_of_sound: X3DAUDIO_SPEED_OF_SOUND,
            handle,
        }
    );
    assert!(
        init != ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3,
            speed_of_sound: 340.0,
            handle,
        }
    );
    assert!(
        init != ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3,
            speed_of_sound: X3DAUDIO_SPEED_OF_SOUND,
            handle: other_handle,
        }
    );

    let calc = legacy_x3daudio_calculate(
        handle,
        0x1000,
        0x2000,
        X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
        0x3000,
    );
    assert!(
        calc == ForwardedCall::F3DAudioCalculate {
            handle,
            listener: 0x1000,
            emitter: 0x2000,
            flags: X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
            out: 0x3000,
        }
    );
    assert!(
        calc != ForwardedCall::F3DAudioCalculate {
            handle: other_handle,
            listener: 0x1000,
            emitter: 0x2000,
            flags: X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
            out: 0x3000,
        }
    );
    assert!(
        calc != ForwardedCall::F3DAudioCalculate {
            handle,
            listener: 0x1001,
            emitter: 0x2000,
            flags: X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
            out: 0x3000,
        }
    );
    assert!(
        calc != ForwardedCall::F3DAudioCalculate {
            handle,
            listener: 0x1000,
            emitter: 0x2001,
            flags: X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
            out: 0x3000,
        }
    );
    assert!(
        calc != ForwardedCall::F3DAudioCalculate {
            handle,
            listener: 0x1000,
            emitter: 0x2000,
            flags: 0,
            out: 0x3000,
        }
    );
    assert!(
        calc != ForwardedCall::F3DAudioCalculate {
            handle,
            listener: 0x1000,
            emitter: 0x2000,
            flags: X3DAUDIO_CALCULATE_MATRIX | X3DAUDIO_CALCULATE_DOPPLER,
            out: 0x3001,
        }
    );
    assert!(init != calc);
}
