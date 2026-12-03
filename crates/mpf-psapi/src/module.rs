use crate::exports::{Export, EXPORTS};

/// `MODULE` in `dlls/psapi/Makefile.in`.
pub const MODULE_NAME: &str = "psapi.dll";

/// `IMPORTLIB` in `dlls/psapi/Makefile.in`.
pub const IMPORT_LIB: &str = "psapi";

/// `VER_PRODUCTVERSION` in `dlls/psapi/Makefile.in`.
pub const PRODUCT_VERSION: [u16; 4] = [5, 1, 2600, 3264];

/// `VER_FILEDESCRIPTION_STR` in `dlls/psapi/Makefile.in`.
pub const FILE_DESCRIPTION: &str = "Wine Process Status Helper";

fn body_with(line: fn(&Export) -> String) -> String {
    let mut body = format!("LIBRARY {MODULE_NAME}\n\nEXPORTS\n");
    for export in &EXPORTS {
        body.push_str(&line(export));
        body.push('\n');
    }
    body
}

/// The `.def` body that `winebuild --def -m32` writes for `psapi.spec`: the `LIBRARY` line and
/// the `EXPORTS` block. The generated header comment is left out.
pub fn def_body() -> String {
    body_with(Export::def_line)
}

/// The `.def` body that `winebuild --def -m32 -b i686-w64-mingw32` writes: as [`def_body`] with
/// `@N` also on the link targets.
pub fn def_body_i386_pe() -> String {
    body_with(Export::def_line_i386_pe)
}

/// The `.def` body that `winebuild --def -m64` writes: as [`def_body`] without `@N` counts.
pub fn def_body_x64() -> String {
    body_with(Export::def_line_x64)
}
