//! `AVIBuildFilterW` (`api.c`): builds the file-dialog filter string from the registered AVI file
//! handlers.
//!
//! Wine reads `HKEY_CLASSES_ROOT\AVIFile\Extensions`, whose subkeys are extensions with a CLSID
//! string as default value, and `HKEY_CLASSES_ROOT\CLSID`, whose subkeys' default values are the
//! handler descriptions. The port takes both as already-read tables in a [`FilterRegistry`]. The
//! two resource strings come from the English `avifil32.rc`.

use crate::AviError;

/// `MAX_FILTERS`: the size of Wine's fixed filter table. Slot 0 is the "all multimedia" entry.
const MAX_FILTERS: usize = 30;

/// `AVIFilter::szClsid` holds 40 `WCHAR`s, so `RegQueryValueW` can return at most 39.
const MAX_CLSID_LEN: usize = 39;

/// `AVIFilter::szExtensions` holds `MAX_FILTERS * 7` `WCHAR`s including the terminator.
const MAX_EXTENSIONS_LEN: usize = MAX_FILTERS * 7 - 1;

/// `szFileExt` holds 10 `WCHAR`s; `RegEnumKeyW` reports `ERROR_MORE_DATA` for 10 or more.
const MAX_EXTENSION_NAME_LEN: usize = 9;

/// `szValue` holds 128 `WCHAR`s, so a description can be at most 127.
const MAX_DESCRIPTION_LEN: usize = 127;

/// `IDS_ALLMULTIMEDIA`.
const ALL_MULTIMEDIA: &str = "All multimedia files";

/// `IDS_ALLFILES`.
const ALL_FILES: &str = "All files (*.*)";

/// One subkey of `AVIFile\Extensions`: the extension and its default value, the CLSID string.
/// `None` is a value `RegQueryValueW` cannot read.
#[derive(Clone, Copy, Debug)]
pub struct FilterExtension<'a> {
    /// The subkey name.
    pub name: &'a str,
    /// The default value, or `None` when reading it fails.
    pub clsid: Option<&'a str>,
}

/// The two registry keys `AVIBuildFilterW` opens. `None` is a key that fails to open.
#[derive(Clone, Copy, Debug)]
pub struct FilterRegistry<'a> {
    /// `AVIFile\Extensions`, in enumeration order.
    pub extensions: Option<&'a [FilterExtension<'a>]>,
    /// `CLSID`: pairs of subkey name and default value. Subkey names compare case-insensitively.
    pub classes: Option<&'a [(&'a str, &'a str)]>,
}

/// Why [`build_filter`] gives up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterError {
    /// An `AVIERR_*` result of the C function.
    Avi(AviError),
    /// A 30th distinct CLSID. C writes past its table there, so the port stops.
    TableOverflow,
    /// A group's extension list no longer fits `szExtensions`. C overruns the entry there.
    ExtensionOverflow,
    /// A CLSID whose description is missing or too long. C leaves `szFilter` unwritten there, so
    /// the output would contain whatever was in the caller's buffer.
    DescriptionUnavailable,
    /// The decoded registry representation contains an embedded NUL.
    InvalidInput,
}

impl From<AviError> for FilterError {
    fn from(error: AviError) -> Self {
        FilterError::Avi(error)
    }
}

/// A filter table entry: a CLSID and the extensions registered to it.
struct Filter {
    clsid: Vec<u16>,
    extensions: Vec<u16>,
}

/// `AVIBuildFilterW` into a buffer of `buffer_len` `WCHAR`s.
///
/// The result is the filter pairs, each a description and a `;`-separated `*.ext` list, each
/// NUL-terminated, then the "All files" pair and the final NUL. The first pair is "All multimedia
/// files" with every extension; then one pair per distinct CLSID in order of first appearance.
/// Enumeration stops at the first extension with a name over 9 characters, a CLSID over 39, or
/// an unreadable CLSID. Fewer than 2 `WCHAR`s is `AVIERR_BADSIZE`; an unopenable key is
/// `AVIERR_ERROR`; a buffer that cannot hold everything plus one spare `WCHAR` is
/// `AVIERR_BUFFERTOOSMALL`. Registry strings must not contain embedded NULs. Comparisons of
/// CLSID values are exact UTF-16 rather than Wine's locale-sensitive `lstrcmpW`; class-key
/// matching approximates Wine's Unicode case folding. These agree for ordinary CLSID strings.
pub fn build_filter(
    registry: &FilterRegistry<'_>,
    buffer_len: usize,
) -> Result<Vec<u16>, FilterError> {
    if buffer_len < 2 {
        return Err(AviError::BadSize.into());
    }
    let extensions = registry.extensions.ok_or(AviError::Error)?;
    let filters = collect_filters(extensions)?;
    let classes = registry.classes.ok_or(AviError::Error)?;
    if classes
        .iter()
        .any(|(name, value)| name.contains('\0') || value.contains('\0'))
    {
        return Err(FilterError::InvalidInput);
    }

    let mut out: Vec<u16> = Vec::new();
    let mut remaining = buffer_len;
    for (n, filter) in filters.iter().enumerate() {
        let description = if n == 0 {
            wide(ALL_MULTIMEDIA)
        } else {
            lookup_description(classes, &filter.clsid)?
        };
        // The description and extension list are copied with `lstrcpynW`, so they are cut to the
        // buffer; the size check below then rejects anything that was cut.
        let needed = description.len() + 1 + filter.extensions.len() + 2;
        if remaining < needed {
            return Err(AviError::BufferTooSmall.into());
        }
        out.extend_from_slice(&description);
        out.push(0);
        out.extend_from_slice(&filter.extensions);
        out.push(0);
        remaining -= needed - 1;
    }

    let all_files = wide(&format!("{ALL_FILES}\0*.*\0\0"));
    if remaining > all_files.len() {
        out.extend_from_slice(&all_files);
        Ok(out)
    } else {
        Err(AviError::BufferTooSmall.into())
    }
}

/// The first loop of `AVIBuildFilterW`: groups the extensions by CLSID.
fn collect_filters(extensions: &[FilterExtension<'_>]) -> Result<Vec<Filter>, FilterError> {
    let mut filters = vec![Filter {
        clsid: Vec::new(),
        extensions: Vec::new(),
    }];
    for extension in extensions {
        if extension.name.contains('\0') || extension.clsid.is_some_and(|s| s.contains('\0')) {
            return Err(FilterError::InvalidInput);
        }
        let name = wide(extension.name);
        if name.len() > MAX_EXTENSION_NAME_LEN {
            break;
        }
        let clsid = match extension.clsid.map(wide) {
            Some(clsid) if clsid.len() <= MAX_CLSID_LEN => clsid,
            _ => break,
        };
        let index = match filters.iter().skip(1).position(|f| f.clsid == clsid) {
            Some(i) => i + 1,
            None => {
                if filters.len() >= MAX_FILTERS {
                    return Err(FilterError::TableOverflow);
                }
                filters.push(Filter {
                    clsid,
                    extensions: Vec::new(),
                });
                filters.len() - 1
            }
        };
        append_extension(&mut filters, index, &name)?;
        append_extension(&mut filters, 0, &name)?;
    }
    Ok(filters)
}

/// `lstrcatW(lp[index].szExtensions, ";*.<name>")`, without the `;` for the first entry.
fn append_extension(filters: &mut [Filter], index: usize, name: &[u16]) -> Result<(), FilterError> {
    let Some(filter) = filters.get_mut(index) else {
        return Err(FilterError::TableOverflow);
    };
    if !filter.extensions.is_empty() {
        filter.extensions.push(u16::from(b';'));
    }
    filter.extensions.extend(wide("*."));
    filter.extensions.extend_from_slice(name);
    if filter.extensions.len() > MAX_EXTENSIONS_LEN {
        return Err(FilterError::ExtensionOverflow);
    }
    Ok(())
}

/// `RegQueryValueW(hKey, szClsid, ...)` under `CLSID`: the first subkey whose name matches
/// case-insensitively, if its value fits `szValue`.
fn lookup_description(classes: &[(&str, &str)], clsid: &[u16]) -> Result<Vec<u16>, FilterError> {
    let description = classes
        .iter()
        .find(|(name, _)| wide_eq_ignore_case(&wide(name), clsid))
        .map(|(_, description)| wide(description))
        .filter(|description| description.len() <= MAX_DESCRIPTION_LEN);
    description.ok_or(FilterError::DescriptionUnavailable)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Case-insensitive comparison over the UTF-16 units, as the registry compares key names. Only
/// characters with a simple one-unit case mapping fold, which covers the CLSID hex digits.
fn wide_eq_ignore_case(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| fold_unit(x) == fold_unit(y))
}

fn fold_unit(unit: u16) -> u16 {
    match char::from_u32(u32::from(unit)) {
        Some(c) => {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(u), None) => u16::try_from(u32::from(u)).unwrap_or(unit),
                _ => unit,
            }
        }
        None => unit,
    }
}
