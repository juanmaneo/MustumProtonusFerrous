pub const X3DAUDIO1_VER: u32 = 6;
pub const XAUDIO2_VER: u32 = 6;

pub const X3DAUDIO_HANDLE_BYTESIZE: usize = 20;

/// `X3DAUDIO_HANDLE` is an opaque byte array filled in by FAudio.
pub type X3dAudioHandle = [u8; X3DAUDIO_HANDLE_BYTESIZE];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallingConvention {
    Cdecl,
    Stdcall,
}

/// `LEGACY_X3DAudioInitialize` is WINAPI for `X3DAUDIO1_VER <= 2`, CDECL otherwise.
pub const LEGACY_INITIALIZE_CALLING_CONVENTION: CallingConvention = if X3DAUDIO1_VER <= 2 {
    CallingConvention::Stdcall
} else {
    CallingConvention::Cdecl
};

/// `X3DAudioCalculate` is CDECL unless `X3DAUDIO1_VER <= 2` (where it is the WINAPI legacy entry).
pub const CALCULATE_CALLING_CONVENTION: CallingConvention = if X3DAUDIO1_VER <= 2 {
    CallingConvention::Stdcall
} else {
    CallingConvention::Cdecl
};

/// A description of the FAudio call made by the shared Wine source. This is not a runtime call;
/// pointers are represented as raw addresses only so the call contract can be inspected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForwardedCall {
    F3DAudioInitialize {
        chanmask: u32,
        speed_of_sound: f32,
        handle: usize,
    },
    F3DAudioCalculate {
        handle: usize,
        listener: usize,
        emitter: usize,
        flags: u32,
        out: usize,
    },
}

impl ForwardedCall {
    pub fn target_name(&self) -> &'static str {
        match self {
            ForwardedCall::F3DAudioInitialize { .. } => "F3DAudioInitialize",
            ForwardedCall::F3DAudioCalculate { .. } => "F3DAudioCalculate",
        }
    }
}

/// Describes `LEGACY_X3DAudioInitialize`'s call to `F3DAudioInitialize` in the shared Wine source.
pub fn legacy_x3daudio_initialize(
    chanmask: u32,
    speed_of_sound: f32,
    handle: usize,
) -> ForwardedCall {
    ForwardedCall::F3DAudioInitialize {
        chanmask,
        speed_of_sound,
        handle,
    }
}

/// Describes `X3DAudioCalculate`'s call to `F3DAudioCalculate` in the shared Wine source. The
/// C implementation casts the X3DAUDIO listener/emitter/DSP pointers to their F3DAUDIO types.
pub fn x3daudio_calculate(
    handle: usize,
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
