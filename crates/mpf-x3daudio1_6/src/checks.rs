use super::*;

#[test]
fn version_constants_are_pinned() {
    assert_eq!(std::hint::black_box(X3DAUDIO1_VER), 6);
    assert_eq!(std::hint::black_box(XAUDIO2_VER), 6);
    assert_eq!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE), 20);
    let handle: X3dAudioHandle = [0; X3DAUDIO_HANDLE_BYTESIZE];
    assert!(core::mem::size_of_val(&handle) == 20);
}

#[test]
fn calling_conventions_are_cdecl() {
    assert!(LEGACY_INITIALIZE_CALLING_CONVENTION == CallingConvention::Cdecl);
    assert!(CALCULATE_CALLING_CONVENTION == CallingConvention::Cdecl);
    assert!(CallingConvention::Cdecl != CallingConvention::Stdcall);
    fn cloned<T: Clone>(value: &T) -> T {
        T::clone(value)
    }

    let copied = LEGACY_INITIALIZE_CALLING_CONVENTION;
    assert!(cloned(&copied) == CallingConvention::Cdecl);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "x3daudio1_6.dll");
    assert!(EXPORTS.len() == 2);

    let calc = find_by_name("X3DAudioCalculate").unwrap();
    assert!(calc.ordinal.is_none());
    assert!(calc.target == "X3DAudioCalculate");
    assert!(calc.calling_convention == "cdecl");
    assert!(calc.args == ["ptr", "ptr", "ptr", "long", "ptr"]);

    let init = find_by_name("X3DAudioInitialize").unwrap();
    assert!(init.ordinal.is_none());
    assert!(init.target == "LEGACY_X3DAudioInitialize");
    assert!(init.calling_convention == "cdecl");
    assert!(init.args == ["long", "float", "ptr"]);

    assert!(calc != init);
    assert!(find_by_name("X3DAudioInitialize8").is_none());
    assert!(find_by_name("LEGACY_X3DAudioInitialize").is_none());
}

#[test]
fn initialize_forwards_to_f3daudio_initialize() {
    let call = legacy_x3daudio_initialize(0x3f, 343.5, 0x1000);
    assert!(
        call == ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3f,
            speed_of_sound: 343.5,
            handle: 0x1000,
        }
    );
    assert!(call.target_name() == "F3DAudioInitialize");
    fn cloned<T: Clone>(value: &T) -> T {
        T::clone(value)
    }

    let copy = call;
    assert!(cloned(&copy) == call);
}

#[test]
fn calculate_forwards_to_f3daudio_calculate() {
    let call = x3daudio_calculate(0x10, 0x20, 0x30, 0x0001_0003, 0x40);
    assert!(
        call == ForwardedCall::F3DAudioCalculate {
            handle: 0x10,
            listener: 0x20,
            emitter: 0x30,
            flags: 0x0001_0003,
            out: 0x40,
        }
    );
    assert!(call.target_name() == "F3DAudioCalculate");
    assert!(call != legacy_x3daudio_initialize(0, 0.0, 0));
}
