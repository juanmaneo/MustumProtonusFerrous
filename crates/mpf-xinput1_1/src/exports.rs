/// `MODULE = xinput1_1.dll` from `dlls/xinput1_1/Makefile.in`.
pub const MODULE_NAME: &str = "xinput1_1.dll";

/// The `@ stdcall` exports of `dlls/xinput1_1/xinput1_1.spec`, in spec order.
pub const EXPORTS: [&str; 5] = [
    "XInputEnable",
    "XInputGetCapabilities",
    "XInputGetDSoundAudioDeviceGuids",
    "XInputSetState",
    "XInputGetState",
];

/// Returns `true` if `name` is exported by `xinput1_1.spec` (case-sensitive).
pub fn is_export(name: &str) -> bool {
    EXPORTS.contains(&name)
}
