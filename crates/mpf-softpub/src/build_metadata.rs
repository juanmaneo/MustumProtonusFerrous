/// `MODULE` from `dlls/softpub/Makefile.in`.
pub const MODULE_NAME: &str = "softpub.dll";

/// Import modules from `dlls/softpub/Makefile.in`.
pub const IMPORTS: [&str; 1] = ["wintrust"];

/// The spec input that defines the module's exports.
pub const SOURCES: [&str; 1] = ["softpub.spec"];

/// `softpub` has no additional `EXTRADLLFLAGS` in its Makefile.
pub const EXTRA_DLL_FLAGS: [&str; 0] = [];
