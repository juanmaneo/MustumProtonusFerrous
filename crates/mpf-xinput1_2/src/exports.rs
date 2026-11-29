/// `MODULE = xinput1_2.dll` from `dlls/xinput1_2/Makefile.in`.
pub const MODULE_NAME: &str = "xinput1_2.dll";

/// The `@ stdcall` exports of `dlls/xinput1_2/xinput1_2.spec`, in spec order.
pub const EXPORTS: [&str; 5] = [
    "XInputEnable",
    "XInputGetCapabilities",
    "XInputGetDSoundAudioDeviceGuids",
    "XInputSetState",
    "XInputGetState",
];

/// Returns `true` if `name` is exported by `xinput1_2.spec` (case-sensitive).
pub fn is_export(name: &str) -> bool {
    EXPORTS.contains(&name)
}
