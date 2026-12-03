# Wine d3d10_1 port status

Reference: Wine 11.22, `dlls/d3d10_1` (`d3d10_1_main.c`, `d3d10_1.spec`, `tests/d3d10_1.c`).
This crate is a **partial, headless model** of the DLL. Device creation needs DXGI and a real
D3D10 core, so those calls are supplied by the caller through `DeviceHost`. Nothing creates a
real device, adapter, factory or swap chain.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `d3d10_1_main.c` `debug_d3d10_driver_type`, `debug_d3d10_feature_level` | Driver-type and feature-level names; `unrecognized` for other values | `driver_type_name`, `feature_level_name`. The FIXME trace output is not emitted |
| `d3d10_1_main.c` `d3d10_create_device1` argument checks | NULL device output, then zero feature level, both `E_INVALIDARG` | `validate_device_args` |
| `d3d10_1_main.c` `d3d10_create_device1` adapter selection | Provided adapter ignores driver type; WARP and hardware enumerate adapter 0; NULL and REFERENCE use the reference rasterizer; SOFTWARE needs a swrast module; other values fail with `E_FAIL` | `select_adapter_source`, `create_device` |
| `d3d10_1_main.c` `d3d10_create_device1` factory acquisition | `GetParent` of the provided adapter, or `CreateDXGIFactory`, before driver dispatch | `DeviceHost::acquire_factory`, called in Wine's order |
| `d3d10_1_main.c` `d3d10_create_device1` core creation | `D3D10CoreCreateDevice` with flags and feature level passed through unchanged (the Wine feature-level cast is an identity) | `DeviceHost::create_device` |
| `D3D10CreateDevice1` | Forwards to `d3d10_create_device1` | `create_device` |
| `D3D10CreateDeviceAndSwapChain1` | Device first, then `IDXGIDevice` query, adapter, factory and `CreateSwapChain`; any failure after the device exists releases it | `create_device_and_swap_chain`, `DeviceHost::create_swap_chain` |
| `d3d10_1.spec` forwarders (`D3D10CompileEffectFromMemory`, `D3D10CreateBlob`, `D3D10GetVertexShaderProfile`, `D3D10StateBlockMask*`, etc.) | Implemented in `d3d10.dll`, not in this DLL | Not ported here; owned by the `d3d10` crate |
| `d3d10_1.spec` `@ stub` exports (`RevertToOldImplementation`, `D3D10DisassembleEffect`, `D3D10GetVersion`, `D3D10PreprocessShader`, `D3D10RegisterLayers`) | No implementation in Wine source | Not ported. Only counted by `STUB_DECLARATIONS` |

No behavior is inferred from export names. The 30 spec declarations are counted in
`EXPORT_DECLARATIONS` for the build contract. Only `D3D10CreateDevice1` and
`D3D10CreateDeviceAndSwapChain1` have bodies in this DLL.

## Portable-model boundaries

- Pointer presence is modeled with `has_*` booleans. Wine's `*device = NULL` and
  `*swapchain = NULL` writes become the absence of a value in the `Result`. A failing call
  returns no device or swap chain.
- `DeviceHost::create_swap_chain` collapses Wine's `IDXGIDevice` query, `GetAdapter`,
  `GetParent` and `CreateSwapChain` into one call. Any of those failing returns `Err(hr)`
  from the host, and that `hr` is surfaced unchanged.
- `DeviceHost::create_device` receives `AdapterSource::Provided` without the adapter itself.
  The host owns the adapter it was given.
- The swap-chain description is not modeled and not validated here. A NULL description or
  an unsupported format reaches the host, which is where DXGI reports them. The Wine tests
  show `DXGI_ERROR_INVALID_CALL` and `E_INVALIDARG` coming from DXGI, not from this DLL.
- Wine calls `CreateDXGIFactory` or `GetParent` before the driver-type switch. A factory
  failure therefore hides an unhandled driver type or a missing swrast module, and this port
  follows that order.
- `AddRef`/`Release` of adapters and factories and the COM refcounts of the returned device
  are host responsibilities. Dropping the host's device value is the port's release.
- WARP falls back to hardware, and NULL falls back to the reference rasterizer. Both are
  Wine FIXME fallbacks and are modeled as such.
- Errors use `CreateDeviceError`, which maps each variant to an HRESULT with `hresult()`.
  Host failures keep their original HRESULT in `FactoryUnavailable`, `DeviceCreation` and
  `SwapChainCreation`.

## Tests and sources

- `tests/device_contract.rs`: name tables, argument validation, adapter selection and error
  messages.
- `tests/device_flow.rs`: host-call ordering, the factory-before-dispatch order, the
  release on swap-chain failure, and conformance cases seeded from `tests/d3d10_1.c`.
  The file was written and run before `create_device`, `create_device_and_swap_chain` and
  `DeviceHost` existed (the initial run failed to compile), then run after implementation.

Seeded Wine cases (the test name and line in `tests/d3d10_1.c` are cited in each test):

- `test_create_device`: NULL device output, unknown driver type, zero feature level, the
  swap-chain path's null-device and zero-level rejections, the no-swap-chain success, and
  the swap-chain success. Failure cases with DXGI-specific HRESULTs (`DXGI_ERROR_INVALID_CALL`,
  BC5 `E_INVALIDARG`) are checked as "device released, hresult propagated".
- The Wine test expects `E_INVALIDARG` for an unknown driver type, marked `todo_wine`. Wine's
  implementation returns `E_FAIL`, and this port follows the implementation.

Not covered by the seeded cases: the successful device on real hardware, `test_device_interfaces`,
and the resource, blend state, shader resource view, GetDC, effect and shader profile tests.
Those exercise `d3d10core`, `d3d10`, `d3d11` or DXGI behavior, not this DLL's own code.

## Coverage and validation

`src/lib.rs` is at 100% regions, lines and functions under
`cargo llvm-cov -p mpf-d3d10_1 --no-cfg-coverage --summary-only` (the `--target-dir` flag is
not accepted by this cargo-llvm-cov version, so `CARGO_TARGET_DIR` was used instead).
