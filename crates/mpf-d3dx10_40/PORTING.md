# Wine d3dx10_40 port status

Reference: Wine 11.22, `dlls/d3dx10_40`. The DLL is mostly a forwarder: its spec defines 176
exports, of which 8 are local and 168 forward to `d3dx10_43`. The local exports are
`D3DX10CheckVersion`, `D3DX10CompileFromMemory`, `D3DX10CreateEffectFromFileA/W`,
`D3DX10CreateEffectFromMemory`, `D3DX10CreateEffectFromResourceA/W`, and
`D3DX10PreprocessShaderFromMemory`. The spec has no `@ stub` entries. This Rust crate is a
**partial, headless model**, not a COM DLL replacement.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `d3dx10_40_main.c` | `D3DX10CheckVersion`: D3D10 SDK version 29 and D3DX10 SDK version 40 | `version.rs`: full logic |
| `d3dx10_40.spec` | 176 exports: 8 local, 168 forwarded to `d3dx10_43`; no `@ stub` | `exports.rs`: name-to-target table and resolution; no forwarded body is run |
| `d3dx10_compiler.c` (built from `PARENTSRC = ../d3dx9_36`) | `create_effect` checks and dispatch; `D3DX10CreateEffectFromMemory/FileA/FileW/ResourceA/ResourceW`; `D3DX10PreprocessShaderFromMemory` NULL check | `effect.rs`: argument checks, DXBC/source dispatch, file and resource error mapping, HRESULTs |
| `d3dx10_compiler.c` | `D3DX10CompileFromMemory` body: forwards to `D3DCompile` only | Not ported as a function (no logic beyond the d3dcompiler call) |
| `d3dx10_compiler.c` | Calls into `D3DCompile`, `D3DPreprocess`, `D3D10CreateEffectFromMemory` | Not ported (external DLL calls) |
| `d3dx_helpers.c` (built from `PARENTSRC`) | `d3dx_load_file` (file I/O); `d3dx_load_resource*` (PE resource lookup) | Only the error mapping that the entry points apply to their results (`FileLoadError`, `EffectError::InvalidData`). The I/O itself is not ported |
| `tests/Makefile.in` | Points at `../../d3dx10_43/tests/d3dx10.c` | No local test sources; see "Tests and sources" |

Wine's `d3dx10_40` source does not implement any behavior beyond these entries. Behavior is
not inferred from export names. The 168 forwarded exports are resolved to their `d3dx10_43`
target by `export_target`, and no function body is ported for them.

## Portable-model boundaries

- Pointers are modeled as options. A NULL `data` is `None`. The `ID3D10Device` pointer is a
  `bool`, where `true` means non-NULL. The device itself is never used.
- `create_effect` returns `EffectInput` instead of calling `D3D10CreateEffectFromMemory`.
  `Compiled` is a `DXBC` container, passed through. `Source` is compiled as entry point `main`
  with the caller's profile. The effect and device objects are not created.
- `effect_input_from_file` takes the loader as `&mut dyn FnMut() -> Result<&[u8],
  FileLoadError>`, standing in for `d3dx_load_file`. The closure runs only after the NULL
  filename check, and before the device check, as in the C code. It is a trait object rather
  than a generic parameter so that every caller shares one copy of the function's code.
  (Generic closures produced a separate monomorphized copy per caller, and coverage could not
  reach 100% for them.)
- `FileLoadError::NotFound` models any `CreateFileW` failure, because Wine reports every open
  failure as `ERROR_FILE_NOT_FOUND`. The entry point maps it to `D3D10_ERROR_FILE_NOT_FOUND`.
- `effect_input_from_resource` takes the bytes that `d3dx_load_resource` located. A missing or
  empty resource fails with `D3DX10_ERR_INVALID_DATA` before `create_effect` runs.
- `preprocess_input` implements only the NULL check. `D3DPreprocess` is not called, and
  the `*hresult` out-parameter is not modeled.
- `EffectError::hresult` returns the HRESULT that the Wine entry point returns for each
  failure. The HRESULT constants are taken from `winerror.h` and `d3dx10.h`.

Not modeled (out of scope for a headless model):

- The `errors` out-parameter writes (`ID3D10Blob`) and the `hresult` out-parameter.
- `shader_flags`, `effect_flags`, defines, and include pass-through. The include default
  sentinel is not modeled.
- The A/W text conversion of the `FileA` and `ResourceA` entry points, including its
  allocation failure (`E_OUTOFMEMORY`).
- The `pump` argument. Wine logs "Asynchronous mode is not supported" and continues
  synchronously, so the argument has no effect and is not modeled.
- The actual file read, `LoadResource`/`LockResource`, and the `D3DCompile`, `D3DPreprocess`,
  and `D3D10CreateEffectFromMemory` calls.
- Forwarded exports: resolution is name-based only. Their bodies live in `d3dx10_43`.

## Tests and sources

`dlls/d3dx10_40/tests/` contains only `Makefile.in`, which points to
`dlls/d3dx10_43/tests/d3dx10.c`. There are no local test sources. Conformance expectations
for the effect entry points were seeded from that file:

- `test_create_effect_from_memory` (line 8558): NULL data, NULL device, and source without a
  profile. Expected results match `effect_input_from_memory`. The device-dependent steps are
  not modeled.
- `test_create_effect_from_file` (line 8635): NULL filename and file-not-found mapping
  (`D3D10_ERROR_FILE_NOT_FOUND`).
- `test_create_effect_from_resource` (line 8735): missing and empty resource
  (`D3DX10_ERR_INVALID_DATA`). The device-dependent steps are not modeled.
- `test_preprocess_shader` (line 8852): NULL data. Its full-path `*hresult` expectations are
  not modeled.

`D3DX10CheckVersion` has no Wine test in `d3dx10_43/tests/d3dx10.c`. Its rows are checked
by hand against `d3dx10_40_main.c` in `oracle_checks.rs`.

The new public-API tests are in `tests/effect_inputs.rs` (18 tests, each citing the Wine
test step, source, or header it checks) and `tests/export_targets.rs`. The tests were written and seen
to fail to compile before `effect.rs` existed, then run green after implementation. The
expectations come from the Wine source and the seeded test cases above. No Wine binary was
run, and no differential C run was performed in this crate.

Coverage was measured with `cargo llvm-cov -p mpf-d3dx10_40 --no-cfg-coverage --summary-only`.
`cargo-llvm-cov` 0.9.1 rejects `--target-dir`, so the target directory is set with
`CARGO_TARGET_DIR=.../target/agents/mpf-d3dx10_40-cov` instead.
