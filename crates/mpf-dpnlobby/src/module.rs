/// `MODULE` in `dlls/dpnlobby/Makefile.in`.
pub const MODULE: &str = "dpnlobby.dll";

/// The module name recorded in the PE export directory.
pub const DLL_NAME: &str = MODULE;

/// `VER_PRODUCTVERSION` in `dlls/dpnlobby/Makefile.in`.
pub const PRODUCT_VERSION: [u16; 4] = [5, 3, 2600, 2180];

/// `VER_FILEDESCRIPTION_STR` in `dlls/dpnlobby/Makefile.in`.
pub const FILE_DESCRIPTION: &str = "Wine DpnLobby dll";

/// `EXTRADLLFLAGS = -Wb,--data-only` in `dlls/dpnlobby/Makefile.in`.
pub const DATA_ONLY: bool = true;

/// winebuild's data-only check: a data-only DLL accepts only forwarded entry points.
pub fn data_only_accepts(is_forward: bool) -> bool {
    !DATA_ONLY || is_forward
}
