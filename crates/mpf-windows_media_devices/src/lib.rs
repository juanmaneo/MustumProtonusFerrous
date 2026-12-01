//! Build-contract subset of Wine `dlls/windows.media.devices`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.media.devices.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// The `Windows.Media.Devices.AudioDeviceRole` values from Wine's IDL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AudioDeviceRole {
    Default = 0,
    Communications = 1,
}

/// The `ERole` values used by the MMDevice API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum EndpointRole {
    Console = 0,
    Multimedia = 1,
    Communications = 2,
}

/// Maps a WinRT audio-device role to the MMDevice role used by Wine.
///
/// Wine uses `eCommunications` only for `AudioDeviceRole_Communications`; its default branch maps
/// the other role to `eMultimedia`.
pub const fn endpoint_role_for_audio_device_role(role: AudioDeviceRole) -> EndpointRole {
    match role {
        AudioDeviceRole::Communications => EndpointRole::Communications,
        AudioDeviceRole::Default => EndpointRole::Multimedia,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.media.devices.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
