//! Argument checks and input dispatch of `create_effect` and the effect entry points in
//! `dlls/d3dx9_36/d3dx10_compiler.c`, as built into `d3dx10_40`.
//!
//! Pointers are modeled as options: a NULL `data` is `None`, and the `ID3D10Device` pointer
//! is modeled as `device: bool`, where `true` means non-NULL.

/// `HRESULT`.
pub type HResult = i32;

const E_FAIL: HResult = 0x8000_4005_u32 as HResult;
const E_OUTOFMEMORY: HResult = 0x8007_000E_u32 as HResult;
const D3DERR_INVALIDCALL: HResult = 0x8876_086C_u32 as HResult;
const D3D10_ERROR_FILE_NOT_FOUND: HResult = 0x8879_0002_u32 as HResult;
const D3DX10_ERR_INVALID_DATA: HResult = 0x8876_0B59_u32 as HResult;

const DXBC_MAGIC: &[u8] = b"DXBC";

/// A failed argument check or loader step, with the `HRESULT` the Wine entry point returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectError {
    /// `data` is NULL in `create_effect` or `D3DX10PreprocessShaderFromMemory`.
    NullData,
    /// `device` is NULL in `create_effect`.
    NullDevice,
    /// `filename` is NULL in `D3DX10CreateEffectFromFileA/W`.
    NullFileName,
    /// `d3dx_load_file` opened the file but could not read it.
    ReadFailed,
    /// `d3dx_load_file` could not allocate the file buffer.
    OutOfMemory,
    /// Source text was given without a profile.
    ProfileRequired,
    /// `d3dx_load_file` could not open the file, and the entry point maps it to
    /// `D3D10_ERROR_FILE_NOT_FOUND`.
    FileNotFound,
    /// `d3dx_load_resource` found no resource or found an empty one.
    InvalidData,
}

impl EffectError {
    /// The `HRESULT` the Wine entry point returns for this error.
    pub fn hresult(self) -> HResult {
        match self {
            Self::NullData | Self::NullDevice | Self::NullFileName | Self::ReadFailed => E_FAIL,
            Self::OutOfMemory => E_OUTOFMEMORY,
            Self::ProfileRequired => D3DERR_INVALIDCALL,
            Self::FileNotFound => D3D10_ERROR_FILE_NOT_FOUND,
            Self::InvalidData => D3DX10_ERR_INVALID_DATA,
        }
    }
}

/// What `create_effect` hands to `D3D10CreateEffectFromMemory`, or to `D3DCompile` first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectInput<'a> {
    /// A `DXBC` container, passed through as is.
    Compiled(&'a [u8]),
    /// Source text, compiled with entry point `main` and the given profile.
    Source { code: &'a [u8], profile: &'a str },
}

/// Failure of `d3dx_load_file`, before the entry point maps it to an `HRESULT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileLoadError {
    /// `CreateFileW` failed. Wine reports every open failure as `ERROR_FILE_NOT_FOUND`.
    NotFound,
    /// The buffer allocation failed.
    OutOfMemory,
    /// `ReadFile` failed or read a different number of bytes than the file size.
    ReadFailed,
}

/// `create_effect` for in-memory data, as used by `D3DX10CreateEffectFromMemory`.
///
/// The NULL data and device checks come first. A `DXBC` container is passed through, and
/// anything else is source text that needs a profile.
pub fn effect_input_from_memory<'a>(
    data: Option<&'a [u8]>,
    device: bool,
    profile: Option<&'a str>,
) -> Result<EffectInput<'a>, EffectError> {
    let data = data.ok_or(EffectError::NullData)?;
    if !device {
        return Err(EffectError::NullDevice);
    }
    if data.starts_with(DXBC_MAGIC) {
        return Ok(EffectInput::Compiled(data));
    }
    let profile = profile.ok_or(EffectError::ProfileRequired)?;
    Ok(EffectInput::Source {
        code: data,
        profile,
    })
}

/// `D3DX10CreateEffectFromFileA/W`. `load` stands in for `d3dx_load_file` and runs only after
/// the NULL filename check, and before the device check, as in the C code. It is a trait object
/// so that every caller shares one copy of this function's code.
pub fn effect_input_from_file<'a>(
    filename: Option<&str>,
    device: bool,
    profile: Option<&'a str>,
    load: &mut dyn FnMut() -> Result<&'a [u8], FileLoadError>,
) -> Result<EffectInput<'a>, EffectError> {
    if filename.is_none() {
        return Err(EffectError::NullFileName);
    }
    let data = load().map_err(file_load_error)?;
    effect_input_from_memory(Some(data), device, profile)
}

fn file_load_error(error: FileLoadError) -> EffectError {
    match error {
        FileLoadError::NotFound => EffectError::FileNotFound,
        FileLoadError::OutOfMemory => EffectError::OutOfMemory,
        FileLoadError::ReadFailed => EffectError::ReadFailed,
    }
}

/// `D3DX10CreateEffectFromResourceA/W`, where `located` is the bytes of the resource that
/// `d3dx_load_resource` located. A missing or empty resource fails before `create_effect` runs.
pub fn effect_input_from_resource<'a>(
    located: Option<&'a [u8]>,
    device: bool,
    profile: Option<&'a str>,
) -> Result<EffectInput<'a>, EffectError> {
    match located {
        Some(data) if !data.is_empty() => effect_input_from_memory(Some(data), device, profile),
        _ => Err(EffectError::InvalidData),
    }
}

/// The NULL data check of `D3DX10PreprocessShaderFromMemory`. The preprocessing itself is
/// `D3DPreprocess` from d3dcompiler, which is not ported.
pub fn preprocess_input(data: Option<&[u8]>) -> Result<&[u8], EffectError> {
    data.ok_or(EffectError::NullData)
}
