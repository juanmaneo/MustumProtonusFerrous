//! Deterministic stub behavior of `Direct3DShaderValidatorCreate9` from Wine
//! `dlls/d3d9/d3d9_main.c`.

pub type HResult = i32;

pub const S_OK: HResult = 0;
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;

/// Callback shape accepted by the shader validator's `Begin` method.
///
/// The Wine stub accepts but never invokes this callback.
pub type ShaderValidatorCallback = fn(
    file: Option<&str>,
    line: i32,
    arg3: usize,
    message_id: usize,
    message: Option<&str>,
    context: usize,
) -> HResult;

/// Singleton stub returned by Wine's `Direct3DShaderValidatorCreate9`.
#[derive(Debug)]
pub struct ShaderValidator;

static SHADER_VALIDATOR: ShaderValidator = ShaderValidator;

/// Returns the process-wide shader-validator stub.
pub fn create_shader_validator() -> &'static ShaderValidator {
    &SHADER_VALIDATOR
}

impl ShaderValidator {
    /// Clears the output and reports `E_NOINTERFACE` for every interface ID.
    pub fn query_interface(&self, output: &mut Option<&'static ShaderValidator>) -> HResult {
        *output = None;
        E_NOINTERFACE
    }

    /// Mirrors the fixed `AddRef` return value in Wine's stub.
    pub fn add_ref(&self) -> u32 {
        2
    }

    /// Mirrors the fixed `Release` return value in Wine's stub.
    pub fn release(&self) -> u32 {
        1
    }

    /// Accepts all arguments and returns `S_OK`, as the Wine stub does.
    pub fn begin(
        &self,
        _callback: Option<ShaderValidatorCallback>,
        _context: usize,
        _arg3: usize,
    ) -> HResult {
        S_OK
    }

    /// Accepts all instructions and returns `S_OK`, as the Wine stub does.
    pub fn instruction(&self, _file: Option<&str>, _line: i32, _tokens: &[u32]) -> HResult {
        S_OK
    }

    /// Returns `S_OK`, as the Wine stub does.
    pub fn end(&self) -> HResult {
        S_OK
    }
}
