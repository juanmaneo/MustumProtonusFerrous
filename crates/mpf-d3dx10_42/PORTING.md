# Wine d3dx10_42 port status

Reference: Wine 11.22, `dlls/d3dx10_42`. The directory holds `d3dx10_42_main.c`, `d3dx10_42.spec`
and `tests/`. `Makefile.in` sets `EXTRADEFS=-DD3DX10_SDK_VERSION=42` and
`PARENTSRC=../d3dx9_36`, so the sources `d3dx10_compiler.c` and `d3dx_helpers.c` are built from
`dlls/d3dx9_36`. The Rust crate is a **partial, headless model**, not a DLL replacement.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `d3dx10_42_main.c` | `D3DX10CheckVersion`: D3D SDK 29 and D3DX SDK 42 | `version.rs`: `d3dx10_check_version` |
| `d3dx10_42.spec` | 176 exports: 8 local (unforwarded), 168 forwarded to `d3dx10_43` | `exports.rs`: `resolve_export`; `tests/export_surface.rs` checks every entry |
| `d3dx9_36/d3dx10_compiler.c`: `create_effect` | Null data or device gives `E_FAIL` before `errors` is cleared. Non-`DXBC` data (including fewer than 4 bytes) needs a profile (`D3DERR_INVALIDCALL` otherwise). Compile with `main` and the flags, then create the effect. Compile failure returns its HRESULT with messages. Create failure keeps any warnings | `compiler.rs`: `create_effect` (internal), reached through the three `D3DX10CreateEffectFrom*` ports |
| `d3dx10_compiler.c`: `D3DX10CreateEffectFromMemory` | Pass-through to `create_effect` (pump is FIXME-only, `include` defaults to the standard file include) | `d3dx10_create_effect_from_memory`; pump and include not modeled |
| `d3dx10_compiler.c`: `D3DX10CreateEffectFromFileA` / `W` | NULL name gives `E_FAIL`. `ERROR_FILE_NOT_FOUND` maps to `D3D10_ERROR_FILE_NOT_FOUND`. Other load failures return their HRESULT. Success calls `create_effect` with the path as filename | `d3dx10_create_effect_from_file`; A/W share one function (see boundaries) |
| `d3dx10_compiler.c`: `D3DX10CreateEffectFromResourceA` / `W` | Resource lookup runs first; its failure returns its HRESULT (`D3DX10_ERR_INVALID_DATA`). Then `create_effect` with an optional filename | `d3dx10_create_effect_from_resource`; names are `&str` |
| `d3dx10_compiler.c`: `D3DX10PreprocessShaderFromMemory` | NULL data gives `E_FAIL`. Otherwise `D3DPreprocess` returns the text, or its failure | `d3dx10_preprocess_shader_from_memory`; `hresult` out-param not modeled |
| `d3dx10_compiler.c`: `D3DX10CompileFromMemory` | No NULL check. `D3DCompile` is called with the filename forced to NULL | `d3dx10_compile_from_memory` |
| `d3dx9_36/d3dx_helpers.c` | WIC, DDS, TGA, pixel format and filter helpers, shared with `d3dx9_36` | Not ported here; belongs to the `d3dx9_36` component |

Each compiler entry point has a `D3DCompile` or `D3DPreprocess` side that the host supplies.
The `ShaderHost` trait stands in for `D3DCompile`, `D3DPreprocess`, `D3D10CreateEffectFromMemory`,
`d3dx_load_file` and `d3dx_load_resource_*`. The Rust code makes only the decisions that the
C code makes around those calls. No behavior is inferred from export names.

## Portable-model boundaries

- Pump: Wine prints FIXME and continues. This port has no pump argument.
- `include` and `defines`: not modeled. `D3D_COMPILE_STANDARD_FILE_INCLUDE` handling belongs to
  the real compiler.
- Out-parameters: `errors`, `effect`, `shader_text`, and `hresult` are replaced by return values.
  `errors` is `None` where Wine leaves it NULL or untouched (for example, the missing-profile and
  file-not-found paths). `hresult` is not mirrored into an out-param. Wine's preprocess NULL-data
  call leaves its `hresult` out-param untouched, so the return value is the only result here.
- Filename encoding: `D3DX10CreateEffectFromFileA` converts with `CP_ACP`, and
  `D3DX10CreateEffectFromFileW` and `...ResourceW` convert to ANSI and truncate to `MAX_PATH`.
  This port uses the `&str` value unchanged. Both A and W share one Rust function.
- Resource identity: `MAKEINTRESOURCE` integer IDs are not modeled; names are `&str`.
  `d3dx_load_resource` returns `D3DX10_ERR_INVALID_DATA` for zero-size resources. That host
  decision is not modeled. A zero-length resource is passed to `create_effect` as empty data.
- Loader: `ERROR_FILE_NOT_FOUND` is the `LoadError::NotFound` variant. Other failures carry
  their HRESULT. File-system semantics belong to the host.
- Allocation: `malloc` failures (`E_OUTOFMEMORY`) in the A/W conversions and `create_effect`
  are not modeled.
- Effects: `D3D10CreateEffectFromMemory` and the effect/pool objects are host types
  (`ShaderHost::Effect`, `Device`, `Pool`). Device-backed effect description and refcount checks
  are not reproduced.
- Compiler: `D3DCompile` and `D3DPreprocess` are host services. Only the `>= 40` branch is
  modeled (SDK 42 is at least 40).
- Errors: `EffectError` names the failure class, and `hresult()` returns the Wine HRESULT. Compile
  and preprocess failures carry their own `Failure`.

## Tests and sources

Public-API tests:
- `tests/compiler.rs`: 29 cases on the scripted `FakeHost`. Each case that Wine's `tests/`
  covers cites the Wine test name.
- `tests/export_surface.rs`: 4 cases on the embedded spec. The local names come from the spec
  text, not from the resolver.

In-module tests in `src/exports.rs` cover malformed spec lines in the parser.

Wine's `tests/` directory has no test file of its own. `Makefile.in` takes
`PARENTSRC=../../d3dx10_43/tests`, so the cited cases are in `dlls/d3dx10_43/tests/d3dx10.c`
(`test_create_effect_from_memory`, `test_create_effect_from_file`,
`test_create_effect_from_resource`, `test_preprocess_shader`). Those cases need a real
D3D10 device for their device-backed assertions. Those assertions are not reproduced. The
host-independent error paths are reproduced: the NULL, not-found, missing-profile, and
resource-lookup checks.

Known Wine test expectations that differ from the C code (not claims about Wine's
behavior in general):
- The source-without-profile case expects non-null `errors` (marked `todo_wine`). The C code sets
  `*errors = NULL` before that check, so `errors` is `None` here.
- The non-existent-file case expects `errors` to be NULL (`todo_wine`). The C code never writes
  `errors` on that path, so the out-param keeps its value. This port reports `None`.
