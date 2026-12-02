//! Portable routing for opening LDAP paths and parsing display names.
use crate::{cstr, icase_cmp, path::parse_ldap_path, HResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    BadPathname,
    Bind(HResult),
}

/// The schema check and LDAP connection are delegated to the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenResult<'a> {
    pub host: Option<&'a [u16]>,
    pub port: u32,
    pub object: Option<&'a [u16]>,
    pub bound: bool,
    pub schema_check_required: bool,
}

fn root_dse(value: &[u16]) -> bool {
    icase_cmp(
        value,
        &[
            'r' as u16, 'o' as u16, 'o' as u16, 't' as u16, 'D' as u16, 'S' as u16, 'E' as u16,
        ],
    )
    .is_eq()
}

/// Routes bind failures as Wine does; successful objects may still need a schema check.
pub fn open_path(
    path: &[u16],
    mut bind: impl FnMut(Option<&[u16]>, u32) -> Result<(), HResult>,
) -> Result<OpenResult<'_>, OpenError> {
    let parsed = parse_ldap_path(path).map_err(|_| OpenError::BadPathname)?;
    let mut host = parsed.host;
    let mut object = parsed.object;
    let port = parsed.port;
    if host.is_none() {
        return Ok(OpenResult {
            host,
            port,
            object,
            bound: false,
            schema_check_required: false,
        });
    }
    if host.is_some_and(root_dse) {
        if object.is_some() {
            return Err(OpenError::BadPathname);
        }
        object = host;
        host = None;
    }
    let bound = match bind(host, port) {
        Ok(()) => true,
        Err(error) if host.is_some() && error == 0x8007_203a => {
            host = None;
            object = cstr(path).get(7..);
            if parsed.object.is_some() {
                false
            } else {
                bind(None, port).map_err(OpenError::Bind)?;
                true
            }
        }
        Err(error) => return Err(OpenError::Bind(error)),
    };
    let schema_check_required = bound && object.is_some_and(|value| !root_dse(value));
    Ok(OpenResult {
        host,
        port,
        object,
        bound,
        schema_check_required,
    })
}

/// Tries secure authentication then retries without it, returning consumed UTF-16 units.
pub fn parse_display_name<T, E>(
    name: &[u16],
    mut open: impl FnMut(&[u16], u32) -> Result<T, E>,
) -> Result<(T, usize), E> {
    let name = cstr(name);
    open(name, 1)
        .or_else(|_| open(name, 0))
        .map(|value| (value, name.len()))
}
