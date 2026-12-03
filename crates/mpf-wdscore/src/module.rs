/// `MODULE` from `dlls/wdscore/Makefile.in`; winebuild passes this name to each stub.
pub const MODULE_NAME: &str = "wdscore.dll";

/// `EXTRADLLFLAGS` from `dlls/wdscore/Makefile.in`, split on whitespace.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];

/// Whether the module's extra DLL flags ask winebuild to prefer a native DLL.
pub fn prefers_native() -> bool {
    EXTRA_DLL_FLAGS.contains(&"-Wb,--prefer-native")
}
