# Native `d3d12core.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/d3d12core/{Makefile.in,d3d12core.spec}`,
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c` and
`dlls/ntdll/loader.c`. The module has no C sources or resources; winecrt0
supplies the default entry and shared stub behavior. The
[independent oracle](tests/README.md) checks all six cached source hashes and
exact Makefile/spec text before running Wine.

## Contract ported

This is **Wine-stub compatibility, not Direct3D or VKD3D**. The
[runtime](src/lib.rs) and [definitions](d3d12core.def) expose exactly two public,
named, nonforwarded code exports, with no known signatures:

| Ordinal | Export | Behavior at this pin |
| --- | --- | --- |
| 1 | `D3D12GetInterface` | Executable raising stub |
| 2 | `D3D12SDKVersion` | **Executable raising stub, not SDK version data** |

Both call native `RaiseException(0x80000100, 1, 2, args)`: `EXCEPTION_WINE_STUB`,
noncontinuable, with exactly two `ULONG_PTR` parameters pointing to persistent
NUL-terminated `"d3d12core.dll"` and the exact export name. If it returns, the
stub retries with the same argument-array/string pointers and rereads the IAT
slot. It never returns or invents an x86 argument count/stack pop. Naked x64
assembly reserves 56 bytes with SEH unwind metadata; x86 uses call/pop-relative
module/function/IAT addresses, volatile scratch registers and caller SEH.

The nonexported default entry is `BOOL WINAPI(HINSTANCE, DWORD, void *)`.
Only reason exactly `DLL_PROCESS_ATTACH` (1) calls `DisableThreadLibraryCalls`,
once with the unchanged instance; its result and the reserved pointer are
ignored. Every reason returns exactly TRUE (1). The
[portable model](../mpf-d3d12core/src/lib.rs) describes exception records, not
this entry or native ABI/SEH execution.

## Image and dependencies

This is an unmarked **ordinary DLL**: **4096-byte section / 512-byte file
alignment**, console subsystem 6.0, OS 4.0, PE DLL bit and nonzero executable
entry. Do not reuse wmilib's sub-page/native-subsystem driver packaging.
Wine's loader must retain the PE entry and set `IMAGE_IS_DLL`,
`PROCESS_ATTACHED` and `NO_DLL_CALLS`, not classify it as a driver.

The dependency-free `no_std` staticlib has no allocator, logger, TLS or CRT
initialization; panic-abort falls back to `ud2`, not a stub exception. Only
Windows x86/x64 are supported. Imports are exactly
`KERNEL32.dll!DisableThreadLibraryCalls` and `RaiseException`. The loader,
SEH and these OS functions remain dependencies; no D3D12/VKD3D/Vulkan backend
is implemented or imported.

The [builder](../../xtask/src/d3d12core_dll.rs) uses matching MinGW GCC,
`-shared -nostdlib`, explicit entry/definitions, no timestamp, excluded
implicit exports and disabled x86 stdcall fixups. Before atomic installation,
it validates PE mapping/headers, exact code exports/imports, payload/retry
machine code and x64 unwind coverage, including the nonleaf entry. Path checks
reject pre-existing aliases; Cargo's staticlib is copied to a private staging
inode. Trusted tools and no hostile concurrent path mutation are assumed.

## Offline build

From `/home/neo/dev/mustum`, use the existing bounded target-only runner:

```sh
python3 -B target/phase5-runner/run.py 420 d3d12core-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- d3d12core-dll
python3 -B target/phase5-runner/run.py 420 d3d12core-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- d3d12core-dll --target i686-pc-windows-gnu --build-std
```

Outputs are `target/d3d12core-runtime/d3d12core.dll` and
`target/d3d12core-runtime/i686/d3d12core.dll`. Packages, lockfiles, caches,
HOME/XDG/temp and staging stay under those lanes; the outer runner supplies
seeded offline Cargo state and direct installed tools, with read-only
host/source, no network or automatic toolchain installation. Requires Rust
with naked assembly, matching MinGW GCC/import libraries and timeout; x64
needs installed Windows GNU `core`.

x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement, with no downloads or installed-source/workspace-lockfile edits.
Standalone builds may omit it if x86 target core is installed. The paired
oracle requires `MPF_D3D12CORE_RUNTIME_BUILD_STD=1` on x86 and rejects it on
x64; see [reproduction and confinement](tests/README.md#running).

## Evidence and limits

Both inspected `target/phase5-runner/d3d12core-live-x64-integrated.log` and
`d3d12core-live-x86-integrated.log` report **13 passed**: baseline, paired and
11 helpers. Per probe, both lanes match **2918 stdout lines** and **14 x64 /
27 WoW64 stderr lines**, including the verified path and every dispatcher
diagnostic. Only the checked path and absolute ASLR PCs are normalized;
caller-module offsets/messages/order remain checked. The oracle also runs
live corruption, real-installed-builtin read-only overlay and no-fallback
controls. See its [trace/evidence details](tests/README.md#positive-trace-and-controls).

The separate portable legacy live test needs `target/oracle` fixtures and was
not run; missing prerequisites are not an observed test failure. This ports
the pinned stub/entry contract under Wine, not Direct3D functionality or native
Windows execution. **Phase 5 remains incomplete; global coverage and
workspace-wide validation are not claimed.**
