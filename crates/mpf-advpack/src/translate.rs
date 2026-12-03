//! Destination directories from Wine's `advpack.c` (`set_ldids` and `get_dest_dir`), and the
//! argument checks of `TranslateInfStringW` and `TranslateInfStringExW`.

use crate::{get_parameter, parse_decimal_prefix, strip_quotes, wide_prefix, AdvpackError};

const MAX_PATH: usize = 260;
/// `PREFIX_LEN + 2` units: the registry root field and its terminator.
const PREFIX_BUFFER: usize = 7;
/// `MAX_PATH + 2` units: the registry key and value fields.
const KEY_BUFFER: usize = MAX_PATH + 2;

const EQUALS: u16 = b'=' as u16;
const COMMA: u16 = b',' as u16;
const SPACE: u16 = b' ' as u16;
const SOURCE_DIR: &str = "SourceDir";

/// The registry roots `get_dest_dir` recognizes. Other prefixes never reach the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryRoot {
    LocalMachine,
    CurrentUser,
}

/// One line of an INF section, as `SetupGetLineTextW` and `SetupGetStringFieldW` (index 0) see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfLine {
    /// The full line text, without the NUL.
    pub text: Vec<u16>,
    /// Field 0 of the line, used as the LDID list when the line has no `=`.
    pub first_field: Vec<u16>,
}

/// Fields 1, 2, 3 and 5 of a destination line, as `get_dest_dir` reads them.
///
/// Each field is the raw INF text, before quote stripping. A field absent from the line leaves
/// Wine's buffer unwritten, so an `InfSource` should report such a line as absent instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DestinationFields {
    pub prefix: Vec<u16>,
    pub key: Vec<u16>,
    pub value: Vec<u16>,
    pub fallback: Vec<u16>,
}

/// The INF and registry lookups behind `set_ldids`. Names are wide strings without a NUL.
pub trait InfSource {
    /// The value of `CustomDestination` in `install_section`, which names the destination section.
    fn custom_destination(&self, install_section: &[u16]) -> Option<Vec<u16>>;
    /// The lines of `section` in order, or `None` when the section is absent.
    fn section_lines(&self, section: &[u16]) -> Option<Vec<InfLine>>;
    /// Fields of the first line of `section`, or `None` when the section is absent.
    fn destination_fields(&self, section: &[u16]) -> Option<DestinationFields>;
    /// The data of `value` under `key`, or `None` when `RegOpenKeyW` or `RegQueryValueExW` fails.
    fn registry_value(&self, root: RegistryRoot, key: &[u16], value: &[u16]) -> Option<Vec<u16>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestinationError {
    /// The destination section named by a line's value is absent. Wine calls
    /// `SetupFindFirstLineW` on it and then reads fields from an uninitialized context.
    MissingSection(Vec<u16>),
    /// A field the destination section needs does not fit its fixed buffer. Wine's
    /// `SetupGetStringFieldW` then fails without writing the buffer, which Wine reads anyway.
    OversizedField(Vec<u16>),
}

/// Resolves the directory of each LDID in `install_section`'s `CustomDestination` section.
///
/// Each line's keys are LDIDs (`wcstol` prefixes, `,`-separated) and its value is a destination
/// section, or `SourceDir` when `working_dir` is given. The result is passed to
/// `set_directory_id` in order and stops at the first error. Flags after a value's `,` are
/// not parsed: Wine only prints a FIXME for the 0x04 prompt flag. `SourceDir` is compared with
/// ASCII case folding. Wine's `SetupGetLineTextW` 512-unit line buffer is not modeled.
pub fn set_ldids<I: InfSource>(
    inf: &I,
    install_section: &[u16],
    working_dir: Option<&[u16]>,
    mut set_directory_id: impl FnMut(i32, &[u16]),
) -> Result<(), DestinationError> {
    let Some(custom) = inf.custom_destination(install_section) else {
        return Ok(());
    };
    let Some(lines) = inf.section_lines(wide_prefix(&custom)) else {
        return Ok(());
    };

    for line in lines {
        let text = wide_prefix(&line.text);
        let (key, value) = match text.iter().position(|&unit| unit == EQUALS) {
            Some(index) => (&text[..index], &text[index + 1..]),
            None => (wide_prefix(&line.first_field), text),
        };
        let value = &value[value.iter().take_while(|&&unit| unit == SPACE).count()..];
        let value = &value[..value
            .iter()
            .position(|&unit| unit == COMMA)
            .unwrap_or(value.len())];

        let dest = match working_dir {
            Some(dir) if is_source_dir(value) => wide_prefix(dir)
                .iter()
                .copied()
                .take(MAX_PATH - 1)
                .collect(),
            _ => destination_directory(inf, value)?,
        };

        let mut ldids = key.to_vec();
        ldids.push(0);
        let mut params = Some(0);
        while let Some(token) = get_parameter(&mut ldids, &mut params, COMMA, false) {
            set_directory_id(parse_decimal_prefix(token) as i32, &dest);
        }
    }
    Ok(())
}

/// Argument checks of `TranslateInfStringW`. `required_size_present` is `pdwRequiredSize`.
/// The check does not touch the INF, so the install section is not validated.
pub fn check_translate_inf_string(
    inf_filename: Option<&[u16]>,
    translate_section: Option<&[u16]>,
    translate_key: Option<&[u16]>,
    required_size_present: bool,
) -> Result<(), AdvpackError> {
    if inf_filename.is_none()
        || translate_section.is_none()
        || translate_key.is_none()
        || !required_size_present
    {
        Err(AdvpackError::InvalidArgument)
    } else {
        Ok(())
    }
}

/// Argument checks of `TranslateInfStringExW`, which takes an open INF handle instead of a
/// filename and does not take a required-size pointer.
pub fn check_translate_inf_string_ex(
    hinf_present: bool,
    inf_filename: Option<&[u16]>,
    translate_section: Option<&[u16]>,
    translate_key: Option<&[u16]>,
) -> Result<(), AdvpackError> {
    if !hinf_present
        || inf_filename.is_none()
        || translate_section.is_none()
        || translate_key.is_none()
    {
        Err(AdvpackError::InvalidArgument)
    } else {
        Ok(())
    }
}

/// Argument check of `CloseINFEngine`, which only forwards a non-NULL handle to
/// `SetupCloseInfFile`. Closing the handle itself is OS-bound and not modeled.
pub fn check_close_inf_engine(hinf_present: bool) -> Result<(), AdvpackError> {
    if hinf_present {
        Ok(())
    } else {
        Err(AdvpackError::InvalidArgument)
    }
}

/// `get_dest_dir`: the registry value named by the section's fields, or its fallback directory.
///
/// The registry data is used as stored, without quote stripping. It must fit `MAX_PATH` units
/// including its NUL, because Wine passes a 520-byte buffer to `RegQueryValueExW`.
fn destination_directory<I: InfSource>(
    inf: &I,
    section: &[u16],
) -> Result<Vec<u16>, DestinationError> {
    let fields = inf
        .destination_fields(section)
        .ok_or_else(|| DestinationError::MissingSection(section.to_vec()))?;
    let prefix = read_field(&fields.prefix, PREFIX_BUFFER, section)?;
    let key = read_field(&fields.key, KEY_BUFFER, section)?;
    let value = read_field(&fields.value, KEY_BUFFER, section)?;

    let registry = registry_root(&prefix)
        .and_then(|root| inf.registry_value(root, &key, &value))
        .filter(|data| data.len() <= MAX_PATH)
        .map(|data| wide_prefix(&data).to_vec());
    match registry {
        Some(data) => Ok(data),
        None => read_field(&fields.fallback, MAX_PATH, section),
    }
}

/// Reads one field into a buffer of `capacity` units, then strips quotes as `get_dest_dir` does.
fn read_field(
    field: &[u16],
    capacity: usize,
    section: &[u16],
) -> Result<Vec<u16>, DestinationError> {
    let text = wide_prefix(field);
    if text.len() >= capacity {
        return Err(DestinationError::OversizedField(section.to_vec()));
    }
    let mut buffer = text.to_vec();
    buffer.push(0);
    let mut size = buffer.len();
    strip_quotes(&mut buffer, &mut size);
    buffer.truncate(size.saturating_sub(1));
    Ok(buffer)
}

fn registry_root(prefix: &[u16]) -> Option<RegistryRoot> {
    match String::from_utf16_lossy(prefix).as_str() {
        "HKLM" => Some(RegistryRoot::LocalMachine),
        "HKCU" => Some(RegistryRoot::CurrentUser),
        _ => None,
    }
}

fn is_source_dir(value: &[u16]) -> bool {
    String::from_utf16_lossy(value).eq_ignore_ascii_case(SOURCE_DIR)
}
