/// `MODULE` from `dlls/shdoclc/Makefile.in`.
pub const MODULE_NAME: &str = "shdoclc.dll";

/// `EXTRADLLFLAGS` from `dlls/shdoclc/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--data-only"];

/// The source list from `dlls/shdoclc/Makefile.in`.
pub const SOURCES: [&str; 1] = ["shdoclc.rc"];

/// `shdoclc` has resources only; winebuild must emit a data-only DLL with no code entry point.
pub const DATA_ONLY: bool = true;
