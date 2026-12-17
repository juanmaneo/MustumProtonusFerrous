# Native `mf3216.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/mf3216/{Makefile.in,mf3216.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c` and `dlls/ntdll/loader.c`. The module has no C
source or resources: winecrt0 supplies its default entry and stub behavior.
The [independent oracle](tests/README.md) checks all six source hashes under
`target/wine`, plus exact Makefile/spec text, before Wine starts.

## Contract ported

This is **Wine-stub compatibility, not an EMF-to-WMF converter**.
`src/lib.rs`, `mf3216.def` and `mf3216-i686.def` provide exactly two public,
named, nonforwarded code exports: ordinal 1 `ConvertEmfToWmf`, ordinal 2
`Mf3216DllInitialize`. Neither has a known signature in the Wine spec; neither
is `PRIVATE`. There are no exported entry points or decorated public aliases.

Each stub raises native `RaiseException(0x80000100, 1, 2, args)`:
`EXCEPTION_WINE_STUB`, noncontinuable, exactly two `ULONG_PTR` parameters
pointing to persistent NUL-terminated `"mf3216.dll"` and the exact export name.
If `RaiseException` returns, it retries with the same argument-array/string
pointers; it never returns or invents an x86 argument count/stack pop.
Naked assembly avoids Rust abort landing pads: x64 reserves 56 bytes and has
SEH unwind metadata; x86 uses call/pop-relative module/function/IAT addressing,
volatile scratch registers and caller SEH. The IAT slot is reread on retries.

The nonexported default entry is **`BOOL WINAPI(HINSTANCE, DWORD, void *)`**:
reason exactly `DLL_PROCESS_ATTACH` (1) calls `DisableThreadLibraryCalls`
once with the unchanged full-width instance, ignores that function's result,
never accesses `reserved`, and returns exactly TRUE (1) for every reason.
Entry symbols are `mpf_mf3216_entry` (x64) and `_mpf_mf3216_entry@12` (x86).
The [portable model](../mpf-mf3216/src/lib.rs) describes these decisions and
exception records; it is not a dependency or proof of native ABI execution.

## Image and dependencies

This is an **ordinary DLL**, not wmilib's driver packaging. The unmarked image
has **4096-byte section / 512-byte file alignment**, console subsystem 6.0,
OS version 4.0, the PE DLL bit and a nonzero executable entry. Wine's loader
entry must match the PE entry and be registered/resolved with `IMAGE_IS_DLL`,
`PROCESS_ATTACHED` and `NO_DLL_CALLS`; it must not have a driver's null entry.
Do not reuse wmilib's sub-page/native-subsystem classification workaround.

The dependency-free `no_std` staticlib uses panic-abort, no allocator, TLS,
CRT initialization or module logger. Its panic fallback is `ud2`, not a stub
exception. Only Windows x86/x64 are supported. The image imports exactly
`KERNEL32.dll!DisableThreadLibraryCalls` and `RaiseException`; these OS APIs,
the loader and SEH remain dependencies, not ports supplied here. Wine's
exception dispatcher diagnostics are still observable and checked.

`xtask/src/mf3216_dll.rs` links with matching MinGW GCC, `-shared -nostdlib`,
explicit entry/definitions, `--exclude-all-symbols`, no timestamp and disabled
x86 stdcall fixups. Before atomic installation it validates mapping bounds,
headers, exact exports/imports, stub payload/retry code and x64 unwind records
(including the nonleaf entry). Alias checks reject unsafe pre-existing
inputs/output ancestors; Cargo's archive is staged into a private inode.
These checks assume no hostile concurrent path mutation.

## Build

Run from `/home/neo/dev/mustum` with the existing target-only runner below
(also used by the [oracle](tests/README.md#running)). It supplies direct
installed Cargo/Rust tools, seeded `CARGO_HOME`, HOME/XDG/temp under `target/`,
read-only host/source, no network and no toolchain auto-installation:

```sh
python3 -B target/phase5-runner/run.py 420 mf3216-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- mf3216-dll
python3 -B target/phase5-runner/run.py 420 mf3216-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- mf3216-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/mf3216-runtime/mf3216.dll` and
`target/mf3216-runtime/i686/mf3216.dll`; standalone packages, lockfiles, caches,
staging and temporaries stay in those lanes. Requires Rust supporting naked
assembly, matching MinGW GCC/import libraries and `/usr/bin/timeout`; x64
needs installed Windows GNU `core`. Sysroot/build/link bounds are 10/300/60
seconds, with five-second kill grace.

The x86 `--build-std` route rebuilds core/compiler builtins **offline** from
installed Rust `library/core` and `library/vendor`, with subprocess-scoped
`RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor replacement.
It downloads nothing and rewrites neither installed sources nor the workspace
lockfile. Standalone builds may omit the flag with installed x86 target core;
the paired oracle specifically requires `MPF_MF3216_RUNTIME_BUILD_STD=1` for
x86 and rejects it for x64. Baseline-only probes need no Rust cross-build.

## Evidence and limits

| Architecture | Successful log under `target/phase5-runner/` | Result |
| --- | --- | --- |
| x64 | `mf3216-live-x64-integrated.log` | 11 passed: baseline, paired, 9 helpers |
| x86 WoW64, offline core rebuild | `mf3216-live-x86-integrated.log` | 11 passed: baseline, paired, 9 helpers |

These inspected logs supersede the early pre-integration paired attempts;
live suites were not rerun for this documentation update. Each lane repeats
**2918 stdout lines**: 2880 guarded entry cases, 12 stub catches plus one
positive SEH control, four retry cases, and load/thread/unload/reload checks.
Stderr has **14 x64 / 27 WoW64 lines**, including the verified module path and
all 13 / 26 dispatcher diagnostics. Only that checked path and absolute ASLR
PCs are normalized; caller-module offsets, exact messages and ordering remain
part of repeated/paired equality. Live corruption/no-fallback controls include
read-only mutations over the real installed builtin files; see the oracle.

The separate legacy portable integration test still lacks
`target/oracle/wine-build/dlls/mf3216/x86_64-windows/mf3216.dll`. Its existing
fixture failure is not a failure of the new installed-Wine/fresh-native live
proof; the test is neither removed nor silently skipped. The oracle README
records the unfiltered failure and an explicit focused-host reproduction.
Workspace formatting also has pre-existing unrelated differences; scoped
formatting is not a workspace-wide clean claim.

This completes the source-defined x86/x64 stub/entry contract under Wine,
not metafile conversion, native Windows execution or ported OS dependencies.
**Phase 5 remains incomplete; global coverage completion and workspace-wide
validation are not claimed.**
