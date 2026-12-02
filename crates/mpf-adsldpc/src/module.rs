/// `MODULE` in `dlls/adsldpc/Makefile.in`: the module name every stub passes to winebuild.
pub const MODULE_NAME: &str = "adsldpc.dll";

/// `EXTRADLLFLAGS` in `dlls/adsldpc/Makefile.in`, split on whitespace.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];

/// Whether `EXTRADLLFLAGS` asks winebuild to prefer a native DLL (`-Wb,--prefer-native`).
pub fn prefers_native() -> bool {
    EXTRA_DLL_FLAGS.contains(&"-Wb,--prefer-native")
}
