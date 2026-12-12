/// `S_OK` from `winerror.h`.
pub const S_OK: i32 = 0;

/// One Wine debug event emitted by a `dmusic32` stub.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DebugTrace {
    /// Wine debug channel selected by `WINE_DEFAULT_DEBUG_CHANNEL`.
    pub channel: &'static str,
    /// Function name used by Wine's `FIXME` macro.
    pub function: &'static str,
    /// Message literal from the C source, including its trailing newline.
    pub message: &'static str,
}

const FIXME_MESSAGE: &str = "stub (undocumented function); if you see this, you're probably using native dmusic.dll. Use native dmusic32.dll as well!\n";

/// Trace descriptor for `DMUSIC32_CreateCDirectMusicEmulatePort`.
pub const CREATE_PORT_TRACE: DebugTrace = DebugTrace {
    channel: "dmusic32",
    function: "DMUSIC32_CreateCDirectMusicEmulatePort",
    message: FIXME_MESSAGE,
};

/// Trace descriptor for `DMUSIC32_EnumLegacyDevices`.
pub const ENUM_LEGACY_DEVICES_TRACE: DebugTrace = DebugTrace {
    channel: "dmusic32",
    function: "DMUSIC32_EnumLegacyDevices",
    message: FIXME_MESSAGE,
};

/// `DMUSIC32_CreateCDirectMusicEmulatePort`. Undocumented, unimplemented in Wine:
/// the arguments are ignored and the call always reports success.
pub fn create_cdirectmusic_emulate_port(_ptr1: usize, _ptr2: usize, _ptr3: usize) -> i32 {
    S_OK
}

/// Trace descriptor for `EnumLegacyDevices`.
pub fn enum_legacy_devices_trace() -> DebugTrace {
    ENUM_LEGACY_DEVICES_TRACE
}

/// `DMUSIC32_EnumLegacyDevices`. Undocumented, unimplemented in Wine:
/// the arguments are ignored and the call always reports success.
pub fn enum_legacy_devices(_ptr1: usize, _ptr2: usize) -> i32 {
    S_OK
}

/// Trace descriptor for `CreateCDirectMusicEmulatePort`.
pub fn create_cdirectmusic_emulate_port_trace() -> DebugTrace {
    CREATE_PORT_TRACE
}
