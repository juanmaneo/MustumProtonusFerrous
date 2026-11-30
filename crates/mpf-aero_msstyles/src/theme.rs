/// `PACKTHEM_VERSION` in `dlls/aero.msstyles/aero.rc`, the theme format version. It equals
/// `MSSTYLES_VERSION` in `dlls/uxtheme/msstyles.c`.
pub const PACKTHEM_VERSION: u16 = 0x0003;

/// `VER_FILEDESCRIPTION_STR` in `dlls/aero.msstyles/Makefile.in`.
pub const VER_FILEDESCRIPTION_STR: &str = "Aero Theme";

/// `VER_PRODUCTVERSION` in `dlls/aero.msstyles/Makefile.in`.
pub const VER_PRODUCTVERSION: [u16; 4] = [1, 0, 0, 1];

/// Resolves the selected color and size to the corresponding theme INI text resource.
///
/// As in `MSSTYLES_OpenThemeFile`, omitted names select the first available entry, while supplied
/// names must match an available entry case-insensitively. `MSSTYLES_GetActiveThemeIni` indexes
/// `FILERESNAMES` with `(size_count * color_index) + size_index`.
pub fn selected_theme_ini(
    color_name: Option<&str>,
    size_name: Option<&str>,
) -> Option<&'static str> {
    use crate::names::{COLOR_NAMES, FILE_RES_NAMES, SIZE_NAMES};
    use crate::textfiles::textfile;

    fn entries(list: &str) -> impl Iterator<Item = &str> {
        list.split('\0').take_while(|name| !name.is_empty())
    }

    fn selected_index(entries: &[&str], requested: Option<&str>) -> Option<usize> {
        match requested {
            Some(requested) => entries
                .iter()
                .position(|name| name.eq_ignore_ascii_case(requested)),
            None if entries.is_empty() => None,
            None => Some(0),
        }
    }

    let colors: Vec<_> = entries(COLOR_NAMES).collect();
    let sizes: Vec<_> = entries(SIZE_NAMES).collect();
    let resources: Vec<_> = entries(FILE_RES_NAMES).collect();
    let color_index = selected_index(&colors, color_name)?;
    let size_index = selected_index(&sizes, size_name)?;
    let resource_index = sizes
        .len()
        .checked_mul(color_index)?
        .checked_add(size_index)?;

    // The resource table is indexed by color-major, size-minor order. A malformed or incomplete
    // table must not turn an out-of-range index into a different resource.
    textfile(*resources.get(resource_index)?)
}

/// Whether `data`, the contents of a `PACKTHEM_VERSION` resource, is accepted. `msstyles.c` requires
/// exactly two bytes, reads them as a little-endian `WORD`, and compares the value with the version.
pub fn is_supported_version(data: &[u8]) -> bool {
    data.len() == 2 && u16::from_le_bytes([data[0], data[1]]) == PACKTHEM_VERSION
}
