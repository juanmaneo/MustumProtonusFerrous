use super::*;

#[test]
fn distinguishes_empty_values_and_non_matching_keys() {
    assert_eq!(
        config_list_get_value(b"renderer=;renderer=vulkan", b"renderer"),
        Some(&b""[..])
    );
    assert_eq!(
        config_list_get_value(b"renderer =gl, Renderer=vk;renderers=no3d", b"renderer"),
        None
    );
    assert_eq!(
        config_list_get_value(b"other=1\0;renderer=gl", b"renderer"),
        None
    );
    assert_eq!(
        config_list_get_value(b"renderer=vk\0,renderer=no3d", b"renderer\0",),
        Some(&b"vk"[..])
    );
}
