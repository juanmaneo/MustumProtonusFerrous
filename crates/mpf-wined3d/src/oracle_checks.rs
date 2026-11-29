use super::*;

#[test]
fn renderer_policy_and_no3d_flag() {
    assert_eq!(get_renderer(Renderer::Auto), Renderer::OpenGl);
    for renderer in [Renderer::Vulkan, Renderer::OpenGl, Renderer::No3d] {
        assert_eq!(get_renderer(renderer), renderer);
    }
    assert_eq!(creation_flags(Renderer::No3d, 0x40), 0x42);
    assert_eq!(creation_flags(Renderer::Auto, 0x40), 0x40);
    assert_eq!(creation_flags(Renderer::Vulkan, WINED3D_NO3D), WINED3D_NO3D);
}

#[test]
fn first_delimited_key_wins() {
    assert_eq!(
        config_list_get_value(b"notrenderer=vulkan;renderer=no3d,renderer=gl", b"renderer"),
        Some(&b"no3d"[..])
    );
    assert_eq!(
        config_list_get_value(b"renderer=vulkan", b"renderer"),
        Some(&b"vulkan"[..])
    );
}
