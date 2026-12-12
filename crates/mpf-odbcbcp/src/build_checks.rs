use super::{EXTRA_DLL_FLAGS, MODULE_NAME};

#[test]
fn makefile_metadata_is_pinned() {
    assert_eq!(MODULE_NAME, "odbcbcp.dll");
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--prefer-native"]);
}
