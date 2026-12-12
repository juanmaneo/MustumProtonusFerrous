use super::{ENABLE_ARCHS, EXTRA_DLL_FLAGS, MODULE_NAME, VER_PRODUCTVERSION};

#[test]
fn makefile_metadata_is_pinned() {
    assert_eq!(MODULE_NAME, "olethk32.dll");
    assert_eq!(ENABLE_ARCHS, ["i386"]);
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--prefer-native"]);
    assert_eq!(VER_PRODUCTVERSION, [5, 1, 2600, 0]);
}
