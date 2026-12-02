//! RegInstall string writes (`reg.c`) and OCX dispatch (`advpack.c`, `install.c`).

use crate::{get_parameter, wide_prefix, AdvpackError, Hresult};

fn quoted(value: &[u16]) -> Vec<u16> {
    let mut result = vec![u16::from(b'"')];
    result.extend_from_slice(wide_prefix(value));
    result.push(u16::from(b'"'));
    result
}

fn ascii_lower(unit: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
        unit + 32
    } else {
        unit
    }
}

/// Ordered key/value writes to the INF's Strings section. Inputs are UTF-16.
/// The caller supplies a successfully retrieved module filename and SystemRoot.
/// Wine uses a prefix test, not a path-component test; an empty root also matches.
/// Case folding here is ASCII-only, not Wine's full wcsnicmp table. No resource
/// loading, temporary INI I/O, flush, or ExecuteCab call is performed here.
/// User entries follow predefined entries so duplicates can override them.
pub fn reg_install_strings(
    module_path: &[u16],
    system_root: &[u16],
    entries: &[(Vec<u16>, Vec<u16>)],
) -> Vec<(Vec<u16>, Vec<u16>)> {
    let module = wide_prefix(module_path);
    let root = wide_prefix(system_root);
    let module_quoted = quoted(module);
    // Compare against the quoted module's content, just like mod_path + 1.
    let content = &module_quoted[1..];
    let matches = content.get(..root.len()).is_some_and(|prefix| {
        prefix
            .iter()
            .zip(root)
            .all(|(&a, &b)| ascii_lower(a) == ascii_lower(b))
    });
    let system_module = if matches {
        let mut value: Vec<u16> = "\"%SystemRoot%".encode_utf16().collect();
        value.extend_from_slice(&content[root.len()..]);
        value
    } else {
        module_quoted.clone()
    };
    let mut writes = vec![
        ("_MOD_PATH".encode_utf16().collect(), module_quoted),
        ("_SYS_MOD_PATH".encode_utf16().collect(), system_module),
    ];
    writes.extend(
        entries
            .iter()
            .map(|(name, value)| (wide_prefix(name).to_vec(), quoted(value))),
    );
    writes
}

/// RegisterOCX's filename parsing after ANSI-to-Unicode conversion. Wine parses
/// but ignores the flags and DllInstall parameter; it only calls DllRegisterServer.
pub fn parse_register_ocx(command: &[u16]) -> Result<Vec<u16>, AdvpackError> {
    let mut buffer = command.to_vec();
    buffer.push(0);
    let mut position = Some(0);
    get_parameter(&mut buffer, &mut position, u16::from(b','), true)
        .map(<[u16]>::to_vec)
        .ok_or(AdvpackError::Failed)
}

/// register_ocxs_callback skips failed field reads and names beginning with '@'.
/// An empty successfully retrieved field is not skipped by Wine.
pub fn should_register_ocx(filename: Option<&[u16]>) -> bool {
    filename.is_some_and(|filename| filename.first() != Some(&u16::from(b'@')))
}

/// do_ocx_reg fails if the export is absent, but ignores its return HRESULT.
/// The caller resolves DllRegisterServer/DllUnregisterServer and owns the module.
pub fn invoke_ocx_registration(
    register: Option<impl FnOnce() -> Hresult>,
) -> Result<(), AdvpackError> {
    let register = register.ok_or(AdvpackError::Failed)?;
    let _ = register();
    Ok(())
}
