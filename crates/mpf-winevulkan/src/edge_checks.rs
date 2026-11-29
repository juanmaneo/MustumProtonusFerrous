use super::*;

#[test]
fn null_and_non_global_inputs() {
    assert_eq!(negotiate_loader_icd_interface_version(None), 5);
    assert_eq!(get_global_proc_addr(None), None);
    assert_eq!(get_global_proc_addr(Some(c"vkDestroyInstance")), None);
    assert_eq!(get_global_proc_addr(Some(c"vkcreateinstance")), None);
}
