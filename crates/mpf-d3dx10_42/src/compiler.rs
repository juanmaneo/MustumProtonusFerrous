//! Control flow of Wine's `dlls/d3dx9_36/d3dx10_compiler.c` as built for `D3DX10_SDK_VERSION=42`.
//!
//! The shader compiler, the preprocessor, the D3D10 effect framework and the file and resource
//! loaders are supplied by a [`ShaderHost`]. Every `D3DX10*` entry point here reproduces only
//! the decisions that the C code makes around those calls.

/// `HRESULT`.
pub type HResult = i32;

/// `E_FAIL`.
pub const E_FAIL: HResult = 0x8000_4005_u32 as HResult;

/// `D3DERR_INVALIDCALL`, defined locally in `d3dx10_compiler.c`.
pub const D3DERR_INVALIDCALL: HResult = 0x8876_086C_u32 as HResult;

/// `D3D10_ERROR_FILE_NOT_FOUND`.
pub const D3D10_ERROR_FILE_NOT_FOUND: HResult = 0x8879_0002_u32 as HResult;

/// `D3DX10_ERR_INVALID_DATA`.
pub const D3DX10_ERR_INVALID_DATA: HResult = 0x8876_0B59_u32 as HResult;

const DXBC_MAGIC: &[u8] = b"DXBC";
const ENTRY_POINT: &str = "main";

/// Arguments of a `D3DCompile` call made by `create_effect` or `D3DX10CompileFromMemory`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompileRequest<'a> {
    /// Source bytes. `None` is passed through from the caller and left to the host.
    pub source: Option<&'a [u8]>,
    /// Filename used for include resolution and diagnostics.
    pub filename: Option<&'a str>,
    /// Entry point name.
    pub entry_point: Option<&'a str>,
    /// Shader profile, such as `fx_4_0`.
    pub target: Option<&'a str>,
    /// `D3DCOMPILE_*` shader flags.
    pub shader_flags: u32,
    /// `D3DCOMPILE_*` effect flags, passed as the compiler's effect flags argument.
    pub effect_flags: u32,
}

/// Services that Wine provides outside `d3dx10_compiler.c`.
pub trait ShaderHost {
    /// `ID3D10Device`.
    type Device;
    /// `ID3D10EffectPool`.
    type Pool;
    /// `ID3D10Effect`.
    type Effect;
    /// Module that holds a resource, the `HMODULE` argument.
    type Module;

    /// `D3DCompile`. On success, the blob carries any warnings as messages.
    fn compile(&mut self, request: CompileRequest<'_>) -> Result<Blob, Failure>;

    /// `D3DPreprocess`.
    fn preprocess(&mut self, source: &[u8], filename: Option<&str>) -> Result<Blob, Failure>;

    /// `D3D10CreateEffectFromMemory`.
    fn create_effect(
        &mut self,
        bytecode: &[u8],
        effect_flags: u32,
        device: &Self::Device,
        pool: Option<&Self::Pool>,
    ) -> Result<Self::Effect, HResult>;

    /// `d3dx_load_file`.
    fn load_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError>;

    /// `d3dx_load_resource_a` and `d3dx_load_resource_w`, with the name as a string.
    fn load_resource(
        &mut self,
        module: Option<&Self::Module>,
        name: Option<&str>,
    ) -> Result<Vec<u8>, HResult>;
}

/// Compiler output: the blob and, when the compiler produced any, its messages.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Blob {
    bytes: Vec<u8>,
    messages: Option<Vec<u8>>,
}

impl Blob {
    /// A blob with no messages.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            messages: None,
        }
    }

    /// A blob that carries compiler messages, such as warnings.
    pub fn with_messages(bytes: Vec<u8>, messages: Vec<u8>) -> Self {
        Self {
            bytes,
            messages: Some(messages),
        }
    }

    /// The blob contents.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The compiler messages, if any.
    pub fn messages(&self) -> Option<&[u8]> {
        self.messages.as_deref()
    }
}

/// A failed compiler or preprocessor call, with any messages it produced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure {
    hresult: HResult,
    messages: Option<Vec<u8>>,
}

impl Failure {
    /// A failure with no messages.
    pub fn new(hresult: HResult) -> Self {
        Self {
            hresult,
            messages: None,
        }
    }

    /// A failure with compiler messages, such as error text.
    pub fn with_messages(hresult: HResult, messages: Vec<u8>) -> Self {
        Self {
            hresult,
            messages: Some(messages),
        }
    }

    /// The `HRESULT` that the compiler returned.
    pub fn hresult(&self) -> HResult {
        self.hresult
    }

    /// The compiler messages, if any.
    pub fn messages(&self) -> Option<&[u8]> {
        self.messages.as_deref()
    }
}

/// Failure of a file load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadError {
    /// `ERROR_FILE_NOT_FOUND`.
    NotFound,
    /// Any other load failure, with the `HRESULT` that the loader returned.
    Failed(HResult),
}

/// Compile options for the `D3DX10CreateEffectFrom*` entry points.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectOptions<'a> {
    /// Shader profile for source text. Required when the buffer is not compiled bytecode.
    pub profile: Option<&'a str>,
    /// `D3DCOMPILE_*` shader flags.
    pub shader_flags: u32,
    /// Effect flags, passed to both the compiler and the effect creation.
    pub effect_flags: u32,
}

/// A created effect, with the compiler messages that accompanied it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Created<E> {
    /// The created effect.
    pub effect: E,
    /// Compiler warnings for source input. `None` for bytecode input.
    pub messages: Option<Vec<u8>>,
}

/// Failure of a `D3DX10CreateEffectFrom*` entry point.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectError {
    /// A required argument was absent (`E_FAIL`).
    InvalidArgument,
    /// Source text was given without a profile (`D3DERR_INVALIDCALL`).
    MissingProfile,
    /// The effect file does not exist (`D3D10_ERROR_FILE_NOT_FOUND`).
    FileNotFound,
    /// The compiler, the effect creation, or a loader failed.
    Failed(Failure),
}

impl EffectError {
    /// The `HRESULT` that Wine returns for this error.
    pub fn hresult(&self) -> HResult {
        match self {
            Self::InvalidArgument => E_FAIL,
            Self::MissingProfile => D3DERR_INVALIDCALL,
            Self::FileNotFound => D3D10_ERROR_FILE_NOT_FOUND,
            Self::Failed(failure) => failure.hresult(),
        }
    }
}

/// `D3DX10CreateEffectFromMemory`.
///
/// The pump and `include` arguments are not modeled. The `errors` and `hresult` out-parameters
/// are represented by the returned value.
pub fn d3dx10_create_effect_from_memory<H: ShaderHost>(
    host: &mut H,
    data: Option<&[u8]>,
    filename: Option<&str>,
    options: EffectOptions<'_>,
    device: Option<&H::Device>,
    pool: Option<&H::Pool>,
) -> Result<Created<H::Effect>, EffectError> {
    create_effect(host, data, filename, options, device, pool)
}

/// `D3DX10CreateEffectFromFileA` and `D3DX10CreateEffectFromFileW`.
///
/// Wine converts the name to ANSI and truncates it to `MAX_PATH` before compiling. This port
/// passes the host's `path` string through unchanged.
pub fn d3dx10_create_effect_from_file<H: ShaderHost>(
    host: &mut H,
    path: Option<&str>,
    options: EffectOptions<'_>,
    device: Option<&H::Device>,
    pool: Option<&H::Pool>,
) -> Result<Created<H::Effect>, EffectError> {
    let path = path.ok_or(EffectError::InvalidArgument)?;
    let data = host.load_file(path).map_err(|error| match error {
        LoadError::NotFound => EffectError::FileNotFound,
        LoadError::Failed(hresult) => EffectError::Failed(Failure::new(hresult)),
    })?;
    create_effect(host, Some(&data), Some(path), options, device, pool)
}

/// `D3DX10CreateEffectFromResourceA` and `D3DX10CreateEffectFromResourceW`.
///
/// Resource names are strings here. Integer `MAKEINTRESOURCE` IDs are not modeled.
pub fn d3dx10_create_effect_from_resource<H: ShaderHost>(
    host: &mut H,
    module: Option<&H::Module>,
    name: Option<&str>,
    filename: Option<&str>,
    options: EffectOptions<'_>,
    device: Option<&H::Device>,
    pool: Option<&H::Pool>,
) -> Result<Created<H::Effect>, EffectError> {
    let data = host
        .load_resource(module, name)
        .map_err(|hresult| EffectError::Failed(Failure::new(hresult)))?;
    create_effect(host, Some(&data), filename, options, device, pool)
}

/// `D3DX10PreprocessShaderFromMemory`.
///
/// The `hresult` out-parameter is not modeled. The returned `Result` carries the same value.
pub fn d3dx10_preprocess_shader_from_memory<H: ShaderHost>(
    host: &mut H,
    data: Option<&[u8]>,
    filename: Option<&str>,
) -> Result<Blob, Failure> {
    let data = data.ok_or(Failure::new(E_FAIL))?;
    host.preprocess(data, filename)
}

/// `D3DX10CompileFromMemory`.
///
/// Wine passes a NULL filename to `D3DCompile` here, regardless of the caller. The `pump`
/// argument and the `hresult` out-parameter are not modeled.
pub fn d3dx10_compile_from_memory<H: ShaderHost>(
    host: &mut H,
    data: Option<&[u8]>,
    entry_point: Option<&str>,
    target: Option<&str>,
    shader_flags: u32,
    effect_flags: u32,
) -> Result<Blob, Failure> {
    host.compile(CompileRequest {
        source: data,
        filename: None,
        entry_point,
        target,
        shader_flags,
        effect_flags,
    })
}

/// Wine's static `create_effect`, the shared path of the memory, file and resource entry points.
fn create_effect<H: ShaderHost>(
    host: &mut H,
    data: Option<&[u8]>,
    filename: Option<&str>,
    options: EffectOptions<'_>,
    device: Option<&H::Device>,
    pool: Option<&H::Pool>,
) -> Result<Created<H::Effect>, EffectError> {
    let (Some(data), Some(device)) = (data, device) else {
        return Err(EffectError::InvalidArgument);
    };

    let compiled = if data.starts_with(DXBC_MAGIC) {
        None
    } else {
        let profile = options.profile.ok_or(EffectError::MissingProfile)?;
        let blob = host
            .compile(CompileRequest {
                source: Some(data),
                filename,
                entry_point: Some(ENTRY_POINT),
                target: Some(profile),
                shader_flags: options.shader_flags,
                effect_flags: options.effect_flags,
            })
            .map_err(EffectError::Failed)?;
        Some(blob)
    };

    let bytecode = compiled.as_ref().map_or(data, Blob::bytes);
    let messages = compiled
        .as_ref()
        .and_then(Blob::messages)
        .map(<[u8]>::to_vec);

    let effect = host
        .create_effect(bytecode, options.effect_flags, device, pool)
        .map_err(|hresult| {
            EffectError::Failed(Failure {
                hresult,
                messages: messages.clone(),
            })
        })?;

    Ok(Created { effect, messages })
}
