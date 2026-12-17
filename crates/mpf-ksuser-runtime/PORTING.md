# Native `ksuser.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Sources are `dlls/ksuser/{Makefile.in,ksuser.spec}` and the shared
`libs/winecrt0/{dll_main.c,stub.c}`. Generated version metadata derives from
`include/{common.ver,ntverp.h.in,verrsrc.h}`, `tools/makedep.c` and
`tools/wrc/genres.c`; `tools/winebuild/import.c` and `dlls/ntdll/loader.c`
define export/loader behavior. The [independent oracle](tests/README.md)
checks all eleven cached source hashes plus exact Makefile/spec text.

## Contract ported

This is **Wine-stub compatibility, not kernel streaming**: no real KS device,
allocator, clock, pin or topology-node implementation. The
[runtime](src/lib.rs) and [definitions](ksuser.def) provide four public,
nonforwarded, unknown-signature executable exports:

| Ordinal | Export |
| --- | --- |
| 1 | `KsCreateAllocator` |
| 2 | `KsCreateClock` |
| 3 | `KsCreatePin` |
| 4 | `KsCreateTopologyNode` |

Each calls native `RaiseException(0x80000100, 1, 2, args)`:
`EXCEPTION_WINE_STUB`, noncontinuable, with two `ULONG_PTR` parameters pointing
to persistent NUL-terminated `"ksuser.dll"` and the exact export name. If it
returns, the stub retries with stable argument-array/string pointers and
rereads the IAT slot. It never returns or invents an x86 argument count/stack
pop. Naked x64 assembly reserves 56 bytes with SEH unwind metadata; x86 uses
call/pop-relative module/function/IAT addresses and volatile scratch registers.

The nonexported default entry is `BOOL WINAPI(HINSTANCE, DWORD, void *)`.
Only reason exactly `DLL_PROCESS_ATTACH` (1) calls `DisableThreadLibraryCalls`,
once with the unchanged instance; its result and the reserved pointer are
ignored. Every reason returns exactly TRUE (1). The
[portable model](../mpf-ksuser/src/lib.rs) describes exception records, not
this entry, resources or native ABI/SEH execution.

## Complete version resource

Upstream has no module C or hand-written resource source; its Makefile emits
version metadata. Here the source-owned [ksuser.rc](ksuser.rc), not a copied
builtin blob, supplies exactly **one 864-byte `RT_VERSION`/1/0 leaf** (type 16,
name 1, neutral language 0; codepage/reserved 0). File/product versions are
**5.3.0.900**; all fixed fields, eight strings, en-US Unicode translation
`0409/04b0`, block lengths and padding match the pin. Strings include
`Wine ksuser`, `Wine 11.22` and the complete 1993–2026 Wine copyright notice.

The [builder](../../xtask/src/ksuser_dll.rs) compiles that RC with matching
MinGW windres and validates the entire COFF resource before and after changing
only three valueless-container `wType` words from 1 to 0: `StringFileInfo`,
`040904B0`, `VarFileInfo`. Regression tests require exactly three changed
bytes. This is build-time windres-to-WRC encoding correction, **not version
field/string/padding masking**. The linked tree and every final payload byte
must match a separately constructed expectation. The oracle independently
constructs and checks the complete payload too.

## Image and offline build

An unmarked **ordinary DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and nonzero
executable entry. Wine must record that entry with `IMAGE_IS_DLL`,
`PROCESS_ATTACHED` and `NO_DLL_CALLS`. The dependency-free `no_std` staticlib
has no logger, allocator, TLS or CRT initialization; its panic fallback is
`ud2`, not a stub exception. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`; OS loader/SEH remain dependencies.

From `/home/neo/dev/mustum`, use the existing bounded target-only runner:

```sh
python3 -B target/phase5-runner/run.py 420 ksuser-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- ksuser-dll
python3 -B target/phase5-runner/run.py 420 ksuser-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- ksuser-dll --target i686-pc-windows-gnu --build-std
```

Outputs are `target/ksuser-runtime/ksuser.dll` and
`target/ksuser-runtime/i686/ksuser.dll`. Standalone packages, lockfiles, caches,
HOME/XDG/temp and staging stay in those lanes. The runner supplies direct
installed tools and seeded offline Cargo state, read-only host/source, no
network or automatic toolchain installation. Requires Rust with naked
assembly, matching MinGW GCC/windres/import libraries and timeout; x64 needs
installed Windows GNU `core`.

x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement: no downloads, installed-source or workspace-lockfile edits.
Standalone builds may omit it if x86 target core is installed. The paired
oracle requires `MPF_KSUSER_RUNTIME_BUILD_STD=1` on x86 and rejects it on x64;
see [oracle reproduction](tests/README.md#running).

The builder links `-shared -nostdlib` with explicit entry/definitions and no
implicit exports/timestamp, validates PE geometry, exact exports/imports,
resource bytes, retry machine code and x64 unwind coverage before atomic
installation. It rejects pre-existing path aliases and stages Cargo's archive
into a private inode; trusted tools/no hostile concurrent mutation are assumed.

## Evidence and limits

Both inspected `target/phase5-runner/ksuser-live-x64-integrated.log` and
`ksuser-live-x86-integrated.log` report **15 passed**: baseline, paired and
13 helpers. Per probe, both lanes match **2935 main stdout lines**, **26 x64 /
51 WoW64 stderr lines** including path, and **31 resource stdout lines**.
Full resource loads/mutations, wrong-handle checks, real-installed-builtin
read-only overlays and native-only no-fallback controls are covered; see the
[oracle contract and evidence](tests/README.md#trace-and-live-controls).

The separate portable legacy live test needs `target/oracle` fixtures and was
left unchanged and unrun; absent prerequisites are not an observed failure.
This ports the pinned source-defined stub/entry/resource contract under Wine,
not KS/device functionality or native Windows execution. **Phase 5 remains
incomplete; global coverage and workspace-wide validation are not claimed.**
