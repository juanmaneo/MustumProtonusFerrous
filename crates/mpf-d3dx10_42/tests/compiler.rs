//! Behavior of `dlls/d3dx9_36/d3dx10_compiler.c` as built into `d3dx10_42` (`D3DX10_SDK_VERSION=42`).
//!
//! The scripted host stands in for `D3DCompile`, `D3DPreprocess`, `D3D10CreateEffectFromMemory`
//! and the `d3dx_load_*` loaders. Expectations follow the C control flow. Cases marked "Wine:"
//! are seeded from `dlls/d3dx10_43/tests/d3dx10.c`, the test file that `dlls/d3dx10_42/tests`
//! shares. Wine's device-backed assertions (effect descriptions, refcounts) need a real D3D10
//! device and are not reproduced here.

use std::collections::BTreeMap;

use mpf_d3dx10_42::{
    d3dx10_compile_from_memory, d3dx10_create_effect_from_file, d3dx10_create_effect_from_memory,
    d3dx10_create_effect_from_resource, d3dx10_preprocess_shader_from_memory, Blob, CompileRequest,
    Created, EffectError, EffectOptions, Failure, HResult, LoadError, ShaderHost,
    D3D10_ERROR_FILE_NOT_FOUND, D3DERR_INVALIDCALL, D3DX10_ERR_INVALID_DATA, E_FAIL,
};

const E_OUTOFMEMORY: HResult = 0x8007_000E_u32 as HResult;
const DXBC: &[u8] = b"DXBCbytecode";
const COMPILED: &[u8] = b"DXBCcompiled";
const SOURCE: &[u8] = b"float4 main() : SV_Target { return float4(1.0); }";

#[derive(Clone, Debug, Eq, PartialEq)]
struct CompileCall {
    source: Option<Vec<u8>>,
    filename: Option<String>,
    entry_point: Option<String>,
    target: Option<String>,
    shader_flags: u32,
    effect_flags: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct FakeEffect {
    bytecode: Vec<u8>,
    effect_flags: u32,
    pooled: bool,
}

#[derive(Debug)]
struct FakeDevice;

#[derive(Debug)]
struct FakePool;

#[derive(Debug)]
struct FakeModule {
    resources: BTreeMap<String, Vec<u8>>,
}

impl FakeModule {
    fn with_resource(name: &str, bytes: &[u8]) -> Self {
        Self {
            resources: BTreeMap::from([(name.to_owned(), bytes.to_vec())]),
        }
    }
}

/// Stand-in for the Wine services. Each method records its arguments and returns scripted results.
#[derive(Debug)]
struct FakeHost {
    compile_result: Result<Blob, Failure>,
    preprocess_result: Result<Blob, Failure>,
    create_result: Result<(), HResult>,
    files: BTreeMap<String, Result<Vec<u8>, LoadError>>,
    compiles: Vec<CompileCall>,
    preprocesses: Vec<(Vec<u8>, Option<String>)>,
    creates: Vec<FakeEffect>,
    file_loads: Vec<String>,
    resource_loads: Vec<(bool, Option<String>)>,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            compile_result: Ok(Blob::new(COMPILED.to_vec())),
            preprocess_result: Ok(Blob::new(b"preprocessed".to_vec())),
            create_result: Ok(()),
            files: BTreeMap::new(),
            compiles: Vec::new(),
            preprocesses: Vec::new(),
            creates: Vec::new(),
            file_loads: Vec::new(),
            resource_loads: Vec::new(),
        }
    }
}

impl ShaderHost for FakeHost {
    type Device = FakeDevice;
    type Pool = FakePool;
    type Effect = FakeEffect;
    type Module = FakeModule;

    fn compile(&mut self, request: CompileRequest<'_>) -> Result<Blob, Failure> {
        self.compiles.push(CompileCall {
            source: request.source.map(<[u8]>::to_vec),
            filename: request.filename.map(str::to_owned),
            entry_point: request.entry_point.map(str::to_owned),
            target: request.target.map(str::to_owned),
            shader_flags: request.shader_flags,
            effect_flags: request.effect_flags,
        });
        self.compile_result.clone()
    }

    fn preprocess(&mut self, source: &[u8], filename: Option<&str>) -> Result<Blob, Failure> {
        self.preprocesses
            .push((source.to_vec(), filename.map(str::to_owned)));
        self.preprocess_result.clone()
    }

    fn create_effect(
        &mut self,
        bytecode: &[u8],
        effect_flags: u32,
        _device: &FakeDevice,
        pool: Option<&FakePool>,
    ) -> Result<FakeEffect, HResult> {
        let effect = FakeEffect {
            bytecode: bytecode.to_vec(),
            effect_flags,
            pooled: pool.is_some(),
        };
        self.creates.push(effect.clone());
        self.create_result.map(|()| effect)
    }

    fn load_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError> {
        self.file_loads.push(path.to_owned());
        self.files
            .get(path)
            .cloned()
            .unwrap_or(Err(LoadError::NotFound))
    }

    fn load_resource(
        &mut self,
        module: Option<&FakeModule>,
        name: Option<&str>,
    ) -> Result<Vec<u8>, HResult> {
        self.resource_loads
            .push((module.is_some(), name.map(str::to_owned)));
        module
            .zip(name)
            .and_then(|(module, name)| module.resources.get(name))
            .cloned()
            .ok_or(D3DX10_ERR_INVALID_DATA)
    }
}

fn compile_call(
    source: Option<&[u8]>,
    filename: Option<&str>,
    target: &str,
    shader_flags: u32,
    effect_flags: u32,
) -> CompileCall {
    CompileCall {
        source: source.map(<[u8]>::to_vec),
        filename: filename.map(str::to_owned),
        entry_point: Some("main".to_owned()),
        target: Some(target.to_owned()),
        shader_flags,
        effect_flags,
    }
}

#[test]
fn hresult_constants_match_winerror_and_d3dx10_header() {
    assert_eq!(E_FAIL, 0x8000_4005_u32 as HResult);
    assert_eq!(D3DERR_INVALIDCALL, 0x8876_086C_u32 as HResult);
    assert_eq!(D3D10_ERROR_FILE_NOT_FOUND, 0x8879_0002_u32 as HResult);
    assert_eq!(D3DX10_ERR_INVALID_DATA, 0x8876_0B59_u32 as HResult);
}

#[test]
fn effect_errors_report_their_hresults() {
    assert_eq!(EffectError::InvalidArgument.hresult(), E_FAIL);
    assert_eq!(EffectError::MissingProfile.hresult(), D3DERR_INVALIDCALL);
    assert_eq!(
        EffectError::FileNotFound.hresult(),
        D3D10_ERROR_FILE_NOT_FOUND
    );
    assert_eq!(
        EffectError::Failed(Failure::new(E_OUTOFMEMORY)).hresult(),
        E_OUTOFMEMORY
    );
    assert_eq!(Failure::new(E_FAIL).hresult(), E_FAIL);
    assert_eq!(Failure::new(E_FAIL).messages(), None);
}

// Wine: test_create_effect_from_memory, "Test NULL data." Wine leaves errors and effect untouched.
#[test]
fn memory_null_data_is_invalid_argument() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        None,
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(result, Err(EffectError::InvalidArgument));
    assert!(host.compiles.is_empty());
    assert!(host.creates.is_empty());
}

// Wine: test_create_effect_from_memory, "Test NULL device." Compilation must not start.
#[test]
fn memory_null_device_is_invalid_argument_before_compiling() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        None,
        None,
    );

    assert_eq!(result, Err(EffectError::InvalidArgument));
    assert!(host.compiles.is_empty());
}

// Wine: test_create_effect_from_memory, "Test creating effect from compiled shader."
#[test]
fn memory_bytecode_is_created_without_compiling() {
    let mut host = FakeHost::new();
    let created = d3dx10_create_effect_from_memory(
        &mut host,
        Some(DXBC),
        None,
        EffectOptions {
            effect_flags: 0x34,
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    )
    .expect("bytecode creates an effect");

    assert_eq!(
        created,
        Created {
            effect: FakeEffect {
                bytecode: DXBC.to_vec(),
                effect_flags: 0x34,
                pooled: false,
            },
            messages: None,
        }
    );
    assert!(host.compiles.is_empty());
}

#[test]
fn buffer_shorter_than_the_magic_is_treated_as_source() {
    let mut host = FakeHost::new();
    let created = d3dx10_create_effect_from_memory(
        &mut host,
        Some(b"DX"),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    )
    .expect("short source compiles");

    assert_eq!(
        host.compiles,
        [compile_call(Some(b"DX"), None, "fx_4_0", 0, 0)]
    );
    assert_eq!(created.effect.bytecode, COMPILED);
}

// Wine: test_create_effect_from_memory, "Test creating effect from source without setting profile."
// Wine's test expects non-null errors here, marked todo_wine. Wine's C leaves errors NULL on this
// path, and this port mirrors that.
#[test]
fn memory_source_without_profile_is_invalid_call() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(result, Err(EffectError::MissingProfile));
    assert_eq!(EffectError::MissingProfile.hresult(), D3DERR_INVALIDCALL);
    assert!(host.compiles.is_empty());
    assert!(host.creates.is_empty());
}

// Wine: test_create_effect_from_memory, "Test creating effect from source." The profile is
// "fx_4_0", and entry point "main" and both flag words are passed through.
#[test]
fn memory_source_compiles_with_main_entry_and_creates_from_the_blob() {
    let mut host = FakeHost::new();
    let pool = FakePool;
    let created = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        Some("test.fx"),
        EffectOptions {
            profile: Some("fx_4_0"),
            shader_flags: 0x12,
            effect_flags: 0x34,
        },
        Some(&FakeDevice),
        Some(&pool),
    )
    .expect("source compiles and creates an effect");

    assert_eq!(
        host.compiles,
        [compile_call(
            Some(SOURCE),
            Some("test.fx"),
            "fx_4_0",
            0x12,
            0x34
        )]
    );
    assert_eq!(
        created,
        Created {
            effect: FakeEffect {
                bytecode: COMPILED.to_vec(),
                effect_flags: 0x34,
                pooled: true,
            },
            messages: None,
        }
    );
}

#[test]
fn memory_compile_warnings_travel_with_the_effect() {
    let mut host = FakeHost::new();
    host.compile_result = Ok(Blob::with_messages(
        COMPILED.to_vec(),
        b"warning X3206".to_vec(),
    ));
    let created = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    )
    .expect("warnings do not fail the call");

    assert_eq!(created.messages, Some(b"warning X3206".to_vec()));
    assert_eq!(created.effect.bytecode, COMPILED);
}

#[test]
fn memory_compile_failure_returns_its_hresult_and_messages() {
    let mut host = FakeHost::new();
    host.compile_result = Err(Failure::with_messages(
        E_FAIL,
        b"error X3000: syntax error".to_vec(),
    ));
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::with_messages(
            E_FAIL,
            b"error X3000: syntax error".to_vec(),
        )))
    );
    assert!(host.creates.is_empty());
}

#[test]
fn memory_create_failure_keeps_the_compile_warnings() {
    let mut host = FakeHost::new();
    host.compile_result = Ok(Blob::with_messages(
        COMPILED.to_vec(),
        b"warning X3206".to_vec(),
    ));
    host.create_result = Err(E_OUTOFMEMORY);
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        Some(SOURCE),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::with_messages(
            E_OUTOFMEMORY,
            b"warning X3206".to_vec(),
        )))
    );
    assert_eq!(host.creates.len(), 1);
    assert_eq!(host.creates[0].bytecode, COMPILED);
}

#[test]
fn memory_create_failure_for_bytecode_has_no_messages() {
    let mut host = FakeHost::new();
    host.create_result = Err(E_OUTOFMEMORY);
    let result = d3dx10_create_effect_from_memory(
        &mut host,
        Some(DXBC),
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::new(E_OUTOFMEMORY)))
    );
    assert!(host.compiles.is_empty());
}

// Wine: test_create_effect_from_file, "Test NULL file name."
#[test]
fn file_null_name_is_invalid_argument_before_loading() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_file(
        &mut host,
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(result, Err(EffectError::InvalidArgument));
    assert!(host.file_loads.is_empty());
}

// Wine: test_create_effect_from_file, "Test non-existent file." Wine's test marks the errors
// check todo_wine, and this path never produces messages.
#[test]
fn file_not_found_maps_to_d3d10_file_not_found() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_file(
        &mut host,
        Some("deadbeef"),
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(result, Err(EffectError::FileNotFound));
    assert_eq!(host.file_loads, ["deadbeef"]);
    assert!(host.creates.is_empty());
}

#[test]
fn file_load_failure_returns_the_loader_hresult() {
    let mut host = FakeHost::new();
    host.files.insert(
        "locked.fx".to_owned(),
        Err(LoadError::Failed(E_OUTOFMEMORY)),
    );
    let result = d3dx10_create_effect_from_file(
        &mut host,
        Some("locked.fx"),
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::new(E_OUTOFMEMORY)))
    );
    assert!(host.compiles.is_empty());
}

// Wine: test_create_effect_from_file, "Test creating effect from compiled shader file."
#[test]
fn file_bytecode_is_created_without_compiling() {
    let mut host = FakeHost::new();
    host.files.insert("test.fx".to_owned(), Ok(DXBC.to_vec()));
    let created = d3dx10_create_effect_from_file(
        &mut host,
        Some("test.fx"),
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    )
    .expect("bytecode file creates an effect");

    assert_eq!(created.effect.bytecode, DXBC);
    assert_eq!(host.file_loads, ["test.fx"]);
    assert!(host.compiles.is_empty());
}

// Wine: test_create_effect_from_file, "Test creating effect from source file." The path is the
// filename given to the compiler.
#[test]
fn file_source_compiles_with_the_path_as_filename() {
    let mut host = FakeHost::new();
    host.files.insert("test.fx".to_owned(), Ok(SOURCE.to_vec()));
    let created = d3dx10_create_effect_from_file(
        &mut host,
        Some("test.fx"),
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    )
    .expect("source file compiles and creates an effect");

    assert_eq!(
        host.compiles,
        [compile_call(Some(SOURCE), Some("test.fx"), "fx_4_0", 0, 0)]
    );
    assert_eq!(created.effect.bytecode, COMPILED);
}

// Wine: test_create_effect_from_resource, "Test NULL module." and "Test NULL resource name."
// The lookup runs before the data and device checks, so its error wins even with no device.
#[test]
fn resource_lookup_failure_wins_over_argument_checks() {
    let mut host = FakeHost::new();
    let result = d3dx10_create_effect_from_resource(
        &mut host,
        None,
        None,
        None,
        EffectOptions::default(),
        None,
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::new(D3DX10_ERR_INVALID_DATA)))
    );
    assert_eq!(host.resource_loads, [(false, None)]);
    assert!(host.compiles.is_empty());
}

#[test]
fn resource_null_name_fails_lookup() {
    let mut host = FakeHost::new();
    let module = FakeModule::with_resource("test.fx", DXBC);
    let result = d3dx10_create_effect_from_resource(
        &mut host,
        Some(&module),
        None,
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::new(D3DX10_ERR_INVALID_DATA)))
    );
    assert_eq!(host.resource_loads, [(true, None)]);
}

// Wine: test_create_effect_from_resource, "Test non-existent resource name."
#[test]
fn resource_missing_name_fails_lookup() {
    let mut host = FakeHost::new();
    let module = FakeModule::with_resource("test.fx", DXBC);
    let result = d3dx10_create_effect_from_resource(
        &mut host,
        Some(&module),
        Some("deadbeef"),
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    );

    assert_eq!(
        result,
        Err(EffectError::Failed(Failure::new(D3DX10_ERR_INVALID_DATA)))
    );
    assert_eq!(host.resource_loads, [(true, Some("deadbeef".to_owned()))]);
}

// Wine: test_create_effect_from_resource, "Test creating effect from compiled shader resource."
#[test]
fn resource_bytecode_is_created_without_compiling() {
    let mut host = FakeHost::new();
    let module = FakeModule::with_resource("test.fx", DXBC);
    let created = d3dx10_create_effect_from_resource(
        &mut host,
        Some(&module),
        Some("test.fx"),
        None,
        EffectOptions::default(),
        Some(&FakeDevice),
        None,
    )
    .expect("bytecode resource creates an effect");

    assert_eq!(created.effect.bytecode, DXBC);
    assert_eq!(host.resource_loads, [(true, Some("test.fx".to_owned()))]);
    assert!(host.compiles.is_empty());
}

// Wine: test_create_effect_from_resource, "Test creating effect from source resource." The
// filename is optional and may be NULL.
#[test]
fn resource_source_compiles_without_a_filename() {
    let mut host = FakeHost::new();
    let module = FakeModule::with_resource("test.fx", SOURCE);
    let created = d3dx10_create_effect_from_resource(
        &mut host,
        Some(&module),
        Some("test.fx"),
        None,
        EffectOptions {
            profile: Some("fx_4_0"),
            ..Default::default()
        },
        Some(&FakeDevice),
        None,
    )
    .expect("source resource compiles and creates an effect");

    assert_eq!(
        host.compiles,
        [compile_call(Some(SOURCE), None, "fx_4_0", 0, 0)]
    );
    assert_eq!(created.effect.bytecode, COMPILED);
}

// Wine: test_preprocess_shader, first call (NULL data, expects E_FAIL). Wine leaves its hresult
// out-param untouched on this path, so only the return value is checked here.
#[test]
fn preprocess_null_data_is_invalid_argument() {
    let mut host = FakeHost::new();
    let result = d3dx10_preprocess_shader_from_memory(&mut host, None, None);

    assert_eq!(result, Err(Failure::new(E_FAIL)));
    assert!(host.preprocesses.is_empty());
}

// Wine: test_preprocess_shader, success call (expects S_OK). Wine also checks that its hresult
// out-param mirrors the return value there, and this port returns the value instead.
#[test]
fn preprocess_returns_the_host_text_and_passes_the_filename() {
    let mut host = FakeHost::new();
    let blob = d3dx10_preprocess_shader_from_memory(&mut host, Some(SOURCE), Some("shader.hlsl"))
        .expect("preprocess succeeds");

    assert_eq!(blob.bytes(), b"preprocessed");
    assert_eq!(blob.messages(), None);
    assert_eq!(
        host.preprocesses,
        [(SOURCE.to_vec(), Some("shader.hlsl".to_owned()))]
    );
}

#[test]
fn preprocess_warnings_come_back_with_the_text() {
    let mut host = FakeHost::new();
    host.preprocess_result = Ok(Blob::with_messages(
        b"preprocessed".to_vec(),
        b"warning X3206".to_vec(),
    ));
    let blob = d3dx10_preprocess_shader_from_memory(&mut host, Some(SOURCE), None)
        .expect("warnings do not fail preprocessing");

    assert_eq!(blob.bytes(), b"preprocessed");
    assert_eq!(blob.messages(), Some(&b"warning X3206"[..]));
}

#[test]
fn preprocess_failure_returns_the_host_hresult_and_messages() {
    let mut host = FakeHost::new();
    host.preprocess_result = Err(Failure::with_messages(E_FAIL, b"error".to_vec()));
    let result = d3dx10_preprocess_shader_from_memory(&mut host, Some(SOURCE), None);

    assert_eq!(
        result,
        Err(Failure::with_messages(E_FAIL, b"error".to_vec()))
    );
}

// Wine: D3DX10CompileFromMemory calls D3DCompile with a NULL filename.
#[test]
fn compile_from_memory_forces_a_null_filename() {
    let mut host = FakeHost::new();
    let blob = d3dx10_compile_from_memory(
        &mut host,
        Some(SOURCE),
        Some("main"),
        Some("vs_4_0"),
        0x1,
        0x2,
    )
    .expect("compile succeeds");

    assert_eq!(
        host.compiles,
        [CompileCall {
            source: Some(SOURCE.to_vec()),
            filename: None,
            entry_point: Some("main".to_owned()),
            target: Some("vs_4_0".to_owned()),
            shader_flags: 0x1,
            effect_flags: 0x2,
        }]
    );
    assert_eq!(blob.bytes(), COMPILED);
}

// Wine's D3DX10CompileFromMemory has no NULL check, so the host receives the absent arguments.
#[test]
fn compile_from_memory_passes_absent_arguments_to_the_host() {
    let mut host = FakeHost::new();
    let blob = d3dx10_compile_from_memory(&mut host, None, None, None, 0, 0)
        .expect("the host decides what absent arguments mean");

    assert_eq!(
        host.compiles,
        [CompileCall {
            source: None,
            filename: None,
            entry_point: None,
            target: None,
            shader_flags: 0,
            effect_flags: 0,
        }]
    );
    assert_eq!(blob.bytes(), COMPILED);
}

#[test]
fn compile_from_memory_returns_the_host_failure() {
    let mut host = FakeHost::new();
    host.compile_result = Err(Failure::with_messages(E_FAIL, b"error".to_vec()));
    let result = d3dx10_compile_from_memory(&mut host, Some(SOURCE), None, None, 0, 0);

    assert_eq!(
        result,
        Err(Failure::with_messages(E_FAIL, b"error".to_vec()))
    );
}
