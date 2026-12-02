/// An ATL operation failure or a non-S_OK interface-creator status.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// `DISP_E_EXCEPTION`: malformed script.
    Exception,
    /// `E_FAIL`: a `b` value had an odd length or a non-hex digit.
    Fail,
    /// A registry call failed with this Win32 error code.
    Win32(u32),
    /// A HIMETRIC/pixel conversion received zero DPI.
    ZeroDpi,
    /// `E_INVALIDARG`: an unsupported ATL module structure size.
    InvalidArg,
    /// An HRESULT from a host operation, preserved without Win32 conversion.
    /// Interface creators also use this for non-S_OK success statuses such as S_FALSE.
    Hresult(u32),
}

impl Error {
    pub fn hresult(self) -> u32 {
        match self {
            Error::Exception => 0x8002_0009,
            Error::Fail => 0x8000_4005,
            Error::Win32(code) => hresult_from_win32(code),
            Error::ZeroDpi | Error::InvalidArg => 0x8007_0057,
            Error::Hresult(code) => code,
        }
    }
}

/// `HRESULT_FROM_WIN32`. Non-positive codes pass through unchanged, as the C macro does.
fn hresult_from_win32(code: u32) -> u32 {
    if (code as i32) > 0 {
        0x8007_0000 | (code & 0xffff)
    } else {
        code
    }
}
