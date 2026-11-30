//! Port of `AmsiInitialize`, `AmsiOpenSession`, `AmsiCloseSession`, `AmsiScanBuffer`,
//! `AmsiScanString` and `AmsiUninitialize` from `dlls/amsi/main.c`.

/// `HRESULT`.
pub type Hresult = i32;
/// `HAMSICONTEXT` and `HAMSISESSION`: opaque pointer-sized handles.
pub type Handle = usize;
/// `AMSI_RESULT` from `include/amsi.idl`.
pub type AmsiResult = u32;

pub const S_OK: Hresult = 0;
/// The fixed value stored into every context and session handle.
pub const FAKE_HANDLE: Handle = 0xdead_beef;
pub const AMSI_RESULT_CLEAN: AmsiResult = 0x00;
pub const AMSI_RESULT_NOT_DETECTED: AmsiResult = 0x01;
pub const AMSI_RESULT_BLOCKED_BY_ADMIN_START: AmsiResult = 0x4000;
pub const AMSI_RESULT_BLOCKED_BY_ADMIN_END: AmsiResult = 0x4fff;
pub const AMSI_RESULT_DETECTED: AmsiResult = 0x8000;

/// Safe model of Wine's fault when an AMSI API writes through a NULL out pointer.
///
/// Wine's C implementation dereferences the pointer and does not return an HRESULT. The Rust
/// port reports that fault explicitly instead of reproducing undefined behavior or crashing the
/// test process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NullOutPointer;

fn write_out<T: Copy>(out: Option<&mut T>, value: T) -> Result<(), NullOutPointer> {
    let Some(out) = out else {
        return Err(NullOutPointer);
    };
    *out = value;
    Ok(())
}

/// Models `AmsiInitialize` with a nullable out pointer.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_initialize(context: Option<&mut Handle>) -> Result<Hresult, NullOutPointer> {
    write_out(context, FAKE_HANDLE)?;
    Ok(S_OK)
}

/// Models `AmsiOpenSession` with a nullable out pointer.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_open_session(session: Option<&mut Handle>) -> Result<Hresult, NullOutPointer> {
    write_out(session, FAKE_HANDLE)?;
    Ok(S_OK)
}

/// Models `AmsiScanBuffer` with a nullable result pointer.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_scan_buffer(result: Option<&mut AmsiResult>) -> Result<Hresult, NullOutPointer> {
    write_out(result, AMSI_RESULT_NOT_DETECTED)?;
    Ok(S_OK)
}

/// Models `AmsiScanString` with a nullable result pointer.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_scan_string(result: Option<&mut AmsiResult>) -> Result<Hresult, NullOutPointer> {
    write_out(result, AMSI_RESULT_NOT_DETECTED)?;
    Ok(S_OK)
}

/// Stores `FAKE_HANDLE` into `context` and returns `S_OK`.
pub fn amsi_initialize(context: &mut Handle) -> Hresult {
    *context = FAKE_HANDLE;
    S_OK
}

/// Stores `FAKE_HANDLE` into `session` and returns `S_OK`.
pub fn amsi_open_session(session: &mut Handle) -> Hresult {
    *session = FAKE_HANDLE;
    S_OK
}

/// Does nothing.
pub fn amsi_close_session() {}

/// Stores `AMSI_RESULT_NOT_DETECTED` into `result` and returns `S_OK`.
pub fn amsi_scan_buffer(result: &mut AmsiResult) -> Hresult {
    *result = AMSI_RESULT_NOT_DETECTED;
    S_OK
}

/// Stores `AMSI_RESULT_NOT_DETECTED` into `result` and returns `S_OK`.
pub fn amsi_scan_string(result: &mut AmsiResult) -> Hresult {
    *result = AMSI_RESULT_NOT_DETECTED;
    S_OK
}

/// Does nothing.
pub fn amsi_uninitialize() {}
