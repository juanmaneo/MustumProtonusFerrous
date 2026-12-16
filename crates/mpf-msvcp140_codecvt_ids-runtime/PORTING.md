# Native `msvcp140_codecvt_ids.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/msvcp140_codecvt_ids/{Makefile.in,main.c,msvcp140_codecvt_ids.spec}` and
`libs/winecrt0/{dll_main.c,crt_dllmain.c}`. Pinned copies live under `target/wine`.

## Contract ported

- Four writable, zero-initialized `locale_id { size_t id; }` objects, exported as
  data (`@ extern`) at ordinals 1–4 under the exact MSVC-mangled names
  `?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A`, `…_S_QU…`, `…_UDU…`,
  `…_U_QU…`. They are pointer-sized (8 bytes x64, 4 bytes x86), distinct,
  aligned, and placed in `.bss` (`c0000080`), like Wine's build.
- The module never touches the objects; consumers (msvcp140 locale code) assign
  the ids. `LocaleId` wraps an `UnsafeCell<usize>`, so the storage is mutable
  without `static mut`.
- The nonexported entry point implements winecrt0's default `DllMain`:
  `DisableThreadLibraryCalls(inst)` on process attach (failure ignored), `TRUE`
  for every reason. Wine's `DllMainCRTStartup` constructor/destructor tables are
  empty for this module, so they have no observable counterpart.
- Image header: DLL, CUI subsystem 6.0, OS version 4.0, the same COFF and DLL
  characteristics as Wine (`0x2026`/`0x0160` x64, `0x2106`/`0x0140` x86). The only
  import is `kernel32!DisableThreadLibraryCalls`; there are no resources, TLS,
  or forwarders.

The source contains no `TRACE`/`WARN`/`FIXME` and the default `DllMain` does no
logging, so there is no omitted Wine diagnostic. The mapping label `ported`
covers this x86/x64 source-defined contract, not native-Windows validation.

## Build

```sh
cargo xtask msvcp140_codecvt_ids-dll
cargo xtask msvcp140_codecvt_ids-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/msvcp140_codecvt_ids-runtime/msvcp140_codecvt_ids.dll` and
`target/msvcp140_codecvt_ids-runtime/i686/msvcp140_codecvt_ids.dll`. Both
architectures share `msvcp140_codecvt_ids.def` because data exports carry no
stdcall decoration. The build is offline, `no_std`, and links only `kernel32`.

## Evidence

`tests/live_runtime_oracle.rs` (see [tests/README.md](tests/README.md)) compares
the Wine builtin (`=b`), an unmarked copy of the builtin loaded as native, and a
freshly built candidate (`=n`) against one trace derived from the pinned sources.
Paired x64 and i686 runs passed on 2026-12-16 with identical builtin and
candidate traces.

The portable model in [`mpf-msvcp140_codecvt_ids`](../mpf-msvcp140_codecvt_ids/PORTING.md)
is neither an input to nor the expected output of this DLL.
