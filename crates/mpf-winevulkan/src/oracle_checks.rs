use super::*;

#[test]
fn global_dispatch_table() {
    for (name, expected) in [
        (c"vkCreateInstance", GlobalProc::CreateInstance),
        (
            c"vkEnumerateInstanceExtensionProperties",
            GlobalProc::EnumerateInstanceExtensionProperties,
        ),
        (
            c"vkEnumerateInstanceLayerProperties",
            GlobalProc::EnumerateInstanceLayerProperties,
        ),
        (
            c"vkEnumerateInstanceVersion",
            GlobalProc::EnumerateInstanceVersion,
        ),
        (c"vkGetInstanceProcAddr", GlobalProc::GetInstanceProcAddr),
    ] {
        assert_eq!(get_global_proc_addr(Some(name)), Some(expected));
    }
}

#[test]
fn clamps_loader_version_and_reports_no_layers() {
    for (mut requested, expected) in [(0, 0), (3, 3), (4, 4), (5, 4), (u32::MAX, 4)] {
        assert_eq!(
            negotiate_loader_icd_interface_version(Some(&mut requested)),
            0
        );
        assert_eq!(requested, expected);
    }
    let mut count = 42;
    assert_eq!(enumerate_instance_layer_properties(&mut count), 0);
    assert_eq!(count, 0);
}
