# Native `apisetschema.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/apisetschema/{Makefile.in,apisetschema.spec}`,
`tools/winebuild/{parser.c,spec32.c,build.h}`,
`dlls/ntdll/{unix/loader.c,loader.c}` and `tools/makedep.c`.
Pinned copies live under `target/wine`.

## Contract ported

- Data-only DLL (`EXTRADLLFLAGS = -Wb,--data-only`): no code, entry point,
  exports, imports, resources or other data directories.
- Exactly one read-only `.apiset` section (`0x40000040`), byte-identical to
  Wine's generated namespace: version 6, size `0x14450`, 672 entries,
  namespace flags 0, entry offset `0x1c`, hash factor 31.
- `parse_spec_apiset` / `output_apiset_section`: source-order entries and
  `[host:]target` values, UTF-16 string-pool reuse, one zero value for an
  empty mapping, four-byte alignment, sorted hash/index pairs. Name hashes
  exclude the final hyphen suffix; entry flags are 1.
- Image header: CUI subsystem 6.0, OS version 1.0, image version 0.0,
  entry 0, COFF/DLL characteristics `0x202e`/`0x0160` on x64 and
  `0x210e`/`0x0140` on x86, checksum set.
- ntdll's `load_apiset_dll` maps the installed file read-only, not as an
  image, and publishes the raw section as `PEB::ApiSetMap`. Wine's loader
  and presence APIs consume that map; this port supplies their data, not
  replacement loader code.

The builtin's `.gnu_debuglink` is not reproduced; whole-file identity and
native Windows execution are not claimed. There is no executable module code
or Wine diagnostic to preserve. This completes the source-defined x86/x64
image contract, not ntdll or Phase 5.

## Source-owned inputs

`apisetschema.spec` is a verbatim pinned copy. `src/lib.rs` uses
[`mpf-apisetschema`](../mpf-apisetschema/src/lib.rs) to generate the section
and wraps it in a one-section COFF object without symbols or relocations.
`tests/pinned_sources.rs` (opt-in, `MPF_APISETSCHEMA_RUNTIME_SOURCES=1`)
checks the copy, section and both machine objects against the independent
`tests/data/wine_sources.rs` derivation from `target/wine`.

## Build

```sh
cargo xtask apisetschema-dll
cargo xtask apisetschema-dll --target i686-pc-windows-gnu
```

Outputs: `target/apisetschema-runtime/apisetschema.dll` and
`target/apisetschema-runtime/i686/apisetschema.dll`.
`xtask/src/apisetschema_dll.rs` links the COFF object with
`lld-link /noentry /nodefaultlib`, validates headers, empty directories,
section geometry and all namespace bytes, then applies Wine's stripped
flags and checksum. No Rust code is linked; `--build-std` is inapplicable.

## Evidence

The [live oracle](tests/README.md) compares builtin (`=b`), unmarked builtin
loaded as native, and freshly built native (`=n`) images. Each lane repeats
both the 21-line main trace and the 697-line ApiSetMap trace; paired traces
are identical. Controls cover a one-unit name alteration in both module
and PEB map, an invalid namespace version, and a missing native path.

The ApiSetMap overlay must be present **before wineserver starts**. The
oracle kills and waits before changing the read-only installed-file bind;
x86 WoW64 still uses `/usr/lib/wine/x86_64-windows/apisetschema.dll` for
this map, not the i386 installed path used for ordinary x86 module loads.

Standalone `builtin_baseline` and paired `native_apisetschema_matches_wine`
passed on x64 and x86 on 2026-12-17, recorded in
`target/phase5-runner/apisetschema-live-x64.log` and
`target/phase5-runner/apisetschema-live-x86.log`.
