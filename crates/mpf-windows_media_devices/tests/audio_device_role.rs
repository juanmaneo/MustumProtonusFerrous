use mpf_windows_media_devices::{
    endpoint_role_for_audio_device_role, AudioDeviceRole, EndpointRole,
};

#[test]
fn audio_device_roles_map_to_wine_mmdevice_roles() {
    assert_eq!(AudioDeviceRole::Default as u32, 0);
    assert_eq!(AudioDeviceRole::Communications as u32, 1);
    assert_eq!(EndpointRole::Multimedia as u32, 1);
    assert_eq!(EndpointRole::Communications as u32, 2);

    assert_eq!(
        endpoint_role_for_audio_device_role(AudioDeviceRole::Default),
        EndpointRole::Multimedia
    );
    assert_eq!(
        endpoint_role_for_audio_device_role(AudioDeviceRole::Communications),
        EndpointRole::Communications
    );
}
