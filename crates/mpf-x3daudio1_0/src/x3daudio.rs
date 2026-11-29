pub const X3DAUDIO1_VER: u32 = 0;
pub const XAUDIO2_VER: u32 = 0;

pub const X3DAUDIO_HANDLE_BYTESIZE: usize = 20;
pub const X3DAUDIO_SPEED_OF_SOUND: f32 = 343.5;

pub type X3daudioHandle = [u8; X3DAUDIO_HANDLE_BYTESIZE];

pub const X3DAUDIO_CALCULATE_MATRIX: u32 = 0x0000_0001;
pub const X3DAUDIO_CALCULATE_DELAY: u32 = 0x0000_0002;
pub const X3DAUDIO_CALCULATE_LPF_DIRECT: u32 = 0x0000_0004;
pub const X3DAUDIO_CALCULATE_LPF_REVERB: u32 = 0x0000_0008;
pub const X3DAUDIO_CALCULATE_REVERB: u32 = 0x0000_0010;
pub const X3DAUDIO_CALCULATE_DOPPLER: u32 = 0x0000_0020;
pub const X3DAUDIO_CALCULATE_EMITTER_ANGLE: u32 = 0x0000_0040;
pub const X3DAUDIO_CALCULATE_ZEROCENTER: u32 = 0x0001_0000;
pub const X3DAUDIO_CALCULATE_REDIRECT_TO_LFE: u32 = 0x0002_0000;

pub const INITIALIZE_SYMBOL: &str = "LEGACY_X3DAudioInitialize";

#[derive(PartialEq, Eq)]
pub enum CallingConvention {
    Stdcall,
    Cdecl,
}

/// Port of the `#if X3DAUDIO1_VER <= 2` calling-convention selection in `x3daudio.c`.
pub fn calling_convention_for_version(version: u32) -> CallingConvention {
    if version <= 2 {
        CallingConvention::Stdcall
    } else {
        CallingConvention::Cdecl
    }
}

/// Returns the calling convention selected for this DLL's `X3DAUDIO1_VER`.
pub fn module_calling_convention() -> CallingConvention {
    calling_convention_for_version(X3DAUDIO1_VER)
}

/// Port of the `#if defined(X3DAUDIO1_VER) && X3DAUDIO1_VER <= 2` symbol selection in `x3daudio.c`.
pub fn calculate_symbol_for_version(version: u32) -> &'static str {
    if version <= 2 {
        "LEGACY_X3DAudioCalculate"
    } else {
        "X3DAudioCalculate"
    }
}

/// Returns the calculate symbol name selected for this DLL's `X3DAUDIO1_VER`.
pub fn module_calculate_symbol() -> &'static str {
    calculate_symbol_for_version(X3DAUDIO1_VER)
}

/// Description of a call forwarded to FAudio's `F3DAudioInitialize` or `F3DAudioCalculate`.
#[derive(PartialEq)]
pub enum ForwardedCall {
    F3DAudioInitialize {
        chanmask: u32,
        speed_of_sound: f32,
        handle: X3daudioHandle,
    },
    F3DAudioCalculate {
        handle: X3daudioHandle,
        listener: usize,
        emitter: usize,
        flags: u32,
        out: usize,
    },
}

/// Port of `LEGACY_X3DAudioInitialize`: forwards directly to `F3DAudioInitialize`.
pub fn legacy_x3daudio_initialize(
    chanmask: u32,
    speed_of_sound: f32,
    handle: X3daudioHandle,
) -> ForwardedCall {
    ForwardedCall::F3DAudioInitialize {
        chanmask,
        speed_of_sound,
        handle,
    }
}

/// Port of `LEGACY_X3DAudioCalculate`: forwards directly to `F3DAudioCalculate`.
pub fn legacy_x3daudio_calculate(
    handle: X3daudioHandle,
    listener: usize,
    emitter: usize,
    flags: u32,
    out: usize,
) -> ForwardedCall {
    ForwardedCall::F3DAudioCalculate {
        handle,
        listener,
        emitter,
        flags,
        out,
    }
}
