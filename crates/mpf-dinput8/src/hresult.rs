//! HRESULT values observed in `dinput.h`, `winerror.h`, and the DirectInput 8 implementation.

/// HRESULT bits kept unsigned, matching the neighboring MPF ports.
pub type Hresult = u32;

pub const S_OK: Hresult = 0;
pub const E_NOINTERFACE: Hresult = 0x8000_4002;
pub const E_POINTER: Hresult = 0x8000_4003;
pub const E_INVALIDARG: Hresult = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: Hresult = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111;

pub const DIERR_INVALIDPARAM: Hresult = E_INVALIDARG;
pub const DIERR_NOINTERFACE: Hresult = E_NOINTERFACE;
/// `MAKE_HRESULT(SEVERITY_ERROR, FACILITY_WIN32, ERROR_NOT_READY)`.
pub const DIERR_NOTINITIALIZED: Hresult = 0x8007_0015;
/// `MAKE_HRESULT(SEVERITY_ERROR, FACILITY_WIN32, ERROR_RMODE_APP)`.
pub const DIERR_BETADIRECTINPUTVERSION: Hresult = 0x8007_009a;
/// `MAKE_HRESULT(SEVERITY_ERROR, FACILITY_WIN32, ERROR_OLD_WIN_VERSION)`.
pub const DIERR_OLDDIRECTINPUTVERSION: Hresult = 0x8007_047e;
