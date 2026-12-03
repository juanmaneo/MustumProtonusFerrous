/// `TBS_RESULT` from `include/tbs.h`.
pub type TbsResult = u32;

/// `HRESULT` from `include/winnt.h`, a signed 32-bit value.
pub type Hresult = i32;

/// `TBS_E_TPM_NOT_FOUND` from `include/winerror.h`.
pub const TBS_E_TPM_NOT_FOUND: TbsResult = 0x8028_400F;

/// `E_NOTIMPL` from `include/winerror.h`, stored as the signed `HRESULT` the C function returns.
pub const E_NOTIMPL: Hresult = i32::from_ne_bytes(0x8000_4001_u32.to_ne_bytes());

/// Errors returned by the argument-aware TBS operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceError {
    /// Wine cannot find a TPM.
    TpmNotFound,
    /// Wine has not implemented the operation.
    NotImplemented,
}

impl std::fmt::Display for DeviceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TpmNotFound => f.write_str("TPM not found"),
            Self::NotImplemented => f.write_str("operation not implemented"),
        }
    }
}

impl std::error::Error for DeviceError {}

/// Models `Tbsi_Context_Create`, leaving the output handle untouched.
///
/// # Errors
/// Always returns [`DeviceError::TpmNotFound`], regardless of the arguments.
pub fn tbsi_context_create_with_args(
    _params: Option<&u32>,
    _out: Option<&mut usize>,
) -> Result<(), DeviceError> {
    Err(DeviceError::TpmNotFound)
}

/// Models `Tbsi_GetDeviceInfo`, leaving the output buffer untouched.
///
/// # Errors
/// Always returns [`DeviceError::TpmNotFound`], regardless of the arguments.
pub fn tbsi_get_device_info_with_args(
    _size: u32,
    _info: Option<&mut [u8]>,
) -> Result<(), DeviceError> {
    Err(DeviceError::TpmNotFound)
}

/// Models `GetDeviceIDString`, leaving all outputs untouched.
///
/// # Errors
/// Always returns [`DeviceError::NotImplemented`], regardless of the arguments.
pub fn get_device_id_string_with_args(
    _out: Option<&mut [u16]>,
    _size: u32,
    _used: Option<&mut u32>,
    _tpm: Option<&mut i32>,
) -> Result<(), DeviceError> {
    Err(DeviceError::NotImplemented)
}

/// `Tbsi_Context_Create` from `dlls/tbs/tbs.c`. The C body traces its arguments and returns
/// `TBS_E_TPM_NOT_FOUND` without writing the context handle.
pub fn tbsi_context_create() -> TbsResult {
    TBS_E_TPM_NOT_FOUND
}

/// `Tbsi_GetDeviceInfo` from `dlls/tbs/tbs.c`. The C body traces its arguments and returns
/// `TBS_E_TPM_NOT_FOUND` without writing the info buffer.
pub fn tbsi_get_device_info() -> TbsResult {
    TBS_E_TPM_NOT_FOUND
}

/// `GetDeviceIDString` from `dlls/tbs/tbs.c`. The C body traces its arguments and returns
/// `E_NOTIMPL` without writing the output buffer.
pub fn get_device_id_string() -> Hresult {
    E_NOTIMPL
}
