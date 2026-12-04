//! Safe models of the six declared AMSI functions in `include/amsi.idl`.
//!
//! Pointer inputs are represented by borrowed byte or UTF-16 slices where practical. The models
//! do not read them. Handle inputs are represented as pointer-sized integers, with zero denoting
//! NULL.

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

/// Models `AmsiInitialize` with the safe equivalents of its declared inputs and a nullable out
/// pointer. The app name is ignored, as it is not used by the modeled body.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_initialize(
    _app_name: Option<&[u16]>,
    context: Option<&mut Handle>,
) -> Result<Hresult, NullOutPointer> {
    write_out(context, FAKE_HANDLE)?;
    Ok(S_OK)
}

/// Models `AmsiOpenSession` with its context input and a nullable out pointer.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_open_session(
    _context: Handle,
    session: Option<&mut Handle>,
) -> Result<Hresult, NullOutPointer> {
    write_out(session, FAKE_HANDLE)?;
    Ok(S_OK)
}

/// Models `AmsiScanBuffer` with all declared inputs and a nullable result pointer. The context,
/// buffer, length, content name, and session do not affect the modeled result.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_scan_buffer(
    _context: Handle,
    _buffer: Option<&[u8]>,
    _length: u32,
    _content_name: Option<&[u16]>,
    _session: Handle,
    result: Option<&mut AmsiResult>,
) -> Result<Hresult, NullOutPointer> {
    write_out(result, AMSI_RESULT_NOT_DETECTED)?;
    Ok(S_OK)
}

/// Models `AmsiScanString` with all declared inputs and a nullable result pointer. The input
/// strings, context, and session do not affect the modeled result.
///
/// Returns [`NullOutPointer`] for NULL, which Wine dereferences without checking.
pub fn try_amsi_scan_string(
    _context: Handle,
    _string: Option<&[u16]>,
    _content_name: Option<&[u16]>,
    _session: Handle,
    result: Option<&mut AmsiResult>,
) -> Result<Hresult, NullOutPointer> {
    write_out(result, AMSI_RESULT_NOT_DETECTED)?;
    Ok(S_OK)
}

/// Stores `FAKE_HANDLE` into `context` and returns `S_OK`.
pub fn amsi_initialize(_app_name: Option<&[u16]>, context: &mut Handle) -> Hresult {
    *context = FAKE_HANDLE;
    S_OK
}

/// Stores `FAKE_HANDLE` into `session` and returns `S_OK`.
pub fn amsi_open_session(_context: Handle, session: &mut Handle) -> Hresult {
    *session = FAKE_HANDLE;
    S_OK
}

/// Does nothing, regardless of the supplied context and session.
pub fn amsi_close_session(_context: Handle, _session: Handle) {}

/// Stores `AMSI_RESULT_NOT_DETECTED` into `result` and returns `S_OK`.
pub fn amsi_scan_buffer(
    _context: Handle,
    _buffer: Option<&[u8]>,
    _length: u32,
    _content_name: Option<&[u16]>,
    _session: Handle,
    result: &mut AmsiResult,
) -> Hresult {
    *result = AMSI_RESULT_NOT_DETECTED;
    S_OK
}

/// Stores `AMSI_RESULT_NOT_DETECTED` into `result` and returns `S_OK`.
pub fn amsi_scan_string(
    _context: Handle,
    _string: Option<&[u16]>,
    _content_name: Option<&[u16]>,
    _session: Handle,
    result: &mut AmsiResult,
) -> Hresult {
    *result = AMSI_RESULT_NOT_DETECTED;
    S_OK
}

/// Does nothing, regardless of the supplied context.
pub fn amsi_uninitialize(_context: Handle) {}
