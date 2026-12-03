//! The WTSINFOW and WTS_SESSION_INFOW buffers that Wine fills (win64 layout).
//!
//! Field offsets were measured under Wine 11.22: sizeof(WTSINFOW) is 216, WinStationName is at 32, ConnectTime at 176 and CurrentTime at 208.

use std::fmt;

/// sizeof(WTSINFOW) on win64.
pub const WTSINFOW_SIZE: usize = 216;
/// sizeof(WTS_SESSION_INFOW) on win64: SessionId, the name pointer and State, padded to 8 bytes.
pub const WTS_SESSION_INFOW_SIZE: usize = 24;

const STATE: usize = 0;
const SESSION_ID: usize = 4;
const WIN_STATION_NAME: usize = 32;
const DOMAIN: usize = 96;
const DOMAIN_UNITS: usize = 17;
const USER_NAME: usize = 130;
const USER_NAME_UNITS: usize = 21;
const CURRENT_TIME: usize = 208;
const NAME_POINTER: usize = 8;
const SESSION_STATE: usize = 16;

const WTS_ACTIVE: u32 = 0;
const CONSOLE: &str = "Console";

/// Values WTSQuerySessionInformationW fills into a WTSINFOW.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionInfo<'a> {
    /// The current process session ID.
    pub session_id: u32,
    /// The computer name, as GetComputerNameW returns it.
    pub domain: &'a str,
    /// The user name, as GetUserNameW returns it.
    pub user_name: &'a str,
    /// The current system time as a FILETIME.
    pub current_time: u64,
}

/// Why a session buffer cannot be constructed from the supplied values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionBufferError {
    /// The domain needs `units` UTF-16 units plus a terminator, more than the 17-unit field.
    DomainTooLong { units: usize },
    /// The user name needs `units` UTF-16 units plus a terminator, more than the 21-unit field.
    UserNameTooLong { units: usize },
    /// The name pointer, `base` plus the struct size, does not fit in 64 bits.
    AddressOverflow { base: u64 },
}

impl fmt::Display for SessionBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DomainTooLong { units } => {
                write!(
                    f,
                    "domain of {units} UTF-16 units does not fit WTSINFOW.Domain"
                )
            }
            Self::UserNameTooLong { units } => {
                write!(
                    f,
                    "user name of {units} UTF-16 units does not fit WTSINFOW.UserName"
                )
            }
            Self::AddressOverflow { base } => {
                write!(
                    f,
                    "buffer at {base:#x} is too close to the address space end for its name pointer"
                )
            }
        }
    }
}

impl std::error::Error for SessionBufferError {}

/// The WTSINFOW that WTSQuerySessionInformationW returns for WTSSessionInfo, as raw bytes.
///
/// Byte counters, the connect and logon timestamps, and the session's other fields stay zero, as Wine leaves them.
///
/// # Errors
/// Returns an error if either name does not fit, including its terminator.
pub fn session_info_w_buffer(info: &SessionInfo<'_>) -> Result<Vec<u8>, SessionBufferError> {
    let domain = terminated_units(info.domain, DOMAIN_UNITS)
        .map_err(|units| SessionBufferError::DomainTooLong { units })?;
    let user_name = terminated_units(info.user_name, USER_NAME_UNITS)
        .map_err(|units| SessionBufferError::UserNameTooLong { units })?;

    let mut buf = vec![0u8; WTSINFOW_SIZE];
    put_bytes(&mut buf, STATE, &WTS_ACTIVE.to_le_bytes());
    put_bytes(&mut buf, SESSION_ID, &info.session_id.to_le_bytes());
    put_units(&mut buf, WIN_STATION_NAME, &terminated(CONSOLE));
    put_units(&mut buf, DOMAIN, &domain);
    put_units(&mut buf, USER_NAME, &user_name);
    put_bytes(&mut buf, CURRENT_TIME, &info.current_time.to_le_bytes());
    Ok(buf)
}

/// The WTS_SESSION_INFOW array with the single Console session, as WTSEnumerateSessionsW returns it.
///
/// `base` is the address the buffer will live at. The name pointer is absolute, as Wine's is, and it points just past the struct. The caller must ensure the entire buffer fits at that address.
///
/// # Errors
/// Returns an error if the name pointer cannot be represented in 64 bits.
pub fn enumerate_sessions_w_buffer(
    session_id: u32,
    base: u64,
) -> Result<Vec<u8>, SessionBufferError> {
    let name_address = base
        .checked_add(WTS_SESSION_INFOW_SIZE as u64)
        .ok_or(SessionBufferError::AddressOverflow { base })?;
    let name = terminated(CONSOLE);
    let mut buf = vec![0u8; WTS_SESSION_INFOW_SIZE];
    put_bytes(&mut buf, 0, &session_id.to_le_bytes());
    put_bytes(&mut buf, NAME_POINTER, &name_address.to_le_bytes());
    put_bytes(&mut buf, SESSION_STATE, &WTS_ACTIVE.to_le_bytes());
    buf.extend(name.iter().flat_map(|unit| unit.to_le_bytes()));
    Ok(buf)
}

/// The UTF-16 units of text plus a terminator, or the unit count of text when it does not fit in field_units.
fn terminated_units(text: &str, field_units: usize) -> Result<Vec<u16>, usize> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() >= field_units {
        return Err(units.len());
    }
    Ok(terminated_vec(units))
}

fn terminated(text: &str) -> Vec<u16> {
    terminated_vec(text.encode_utf16().collect())
}

fn terminated_vec(mut units: Vec<u16>) -> Vec<u16> {
    units.push(0);
    units
}

fn put_bytes(buf: &mut [u8], at: usize, bytes: &[u8]) {
    buf[at..at + bytes.len()].copy_from_slice(bytes);
}

fn put_units(buf: &mut [u8], at: usize, units: &[u16]) {
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    put_bytes(buf, at, &bytes);
}
