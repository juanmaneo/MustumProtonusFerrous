# Native `stdole32.tlb` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/stdole32.tlb/{Makefile.in,std_ole_v1.idl}`,
`tools/widl/{typelib.c,write_sltg.c,register.c}` and
`dlls/oleaut32/{typelib.c,typelib.h}`. Version packaging also follows
`include/{common.ver,ntverp.h.in}`, `tools/{makedep.c,wrc/genres.c}` and
Wine's version inputs. Pinned sources are under `target/wine`; the
[live oracle](tests/README.md) checks six source hashes before Wine starts.

## Contract ported

- A data-only PE DLL wrapper (`-Wb,--data-only`), not a COM implementation:
  no code, entry point, exports, imports, TLS or non-resource directories.
  Both wrappers use console subsystem 6.0, OS 1.0 and image version 0.0.
- Both architectures carry the **same 4078-byte Win32 SLTG** typelib, matching
  upstream `--oldtlb --win32`, not MSFT format or an x64-specific typelib.
  Library `stdole`, UUID `00020430-0000-0000-C000-000000000046`, version 1.0,
  restricted, helpstring `OLE Automation`.
- Six types: `GUID`, `DISPPARAMS`, `EXCEPINFO`, `IUnknown`, `IDispatch` and
  `IEnumVARIANT`; **17 record fields, 11 declared methods, 24 parameters**.
  Intrinsic typedefs, nested descriptors, inheritance, names, member IDs,
  flags and source ordering follow the pinned writer/reader, not C layout.
- Intentional quirks: record sizes **16/28/24**, every record field offset
  **zero**, raw LCID `0x409` but reader/API LCID **0**, and Win32 `SYSKIND`
  even in the x64 wrapper. Type vtable sizes remain 12/28/28; only individual
  `FUNCDESC.oVft` offsets scale with the consumer's pointer size (4 or 8).
  Reader-supplied FIN defaults are preserved too.

`src/sltg.rs` serializes a closed typed model checked against the verbatim
licensed `data/std_ole_v1.idl`; it is not a general IDL compiler.
`src/resources.rs` generates registration/version resources and `.res`
packaging. There is **no embedded builtin binary/blob, installed-image input,
or WIDL invocation at build time**. The
[portable constants model](../mpf-stdole32_tlb/src/lib.rs) is separate and is
not evidence of native payload, loader or COM compatibility.

## Wrapper resources

Exactly three neutral-language (0) leaves, named types before numeric types:

| Resource type | Resource name | Bytes |
| --- | --- | --- |
| Named `TYPELIB` | ID 1 | 4078 |
| Named `WINE_REGISTRY` | `DLLS/STDOLE32.TLB/{X86_64,I386}-WINDOWS/STD_OLE_V1_T.RES` | 328 |
| Numeric `RT_VERSION` (16) | ID 1 | 900 |

Only the registry **resource name** changes with wrapper architecture; its
script registers **win32 on both**, with the same UUID/version/restricted
flag and `%MODULE%` placeholder. The version payload is fully source-derived:
10.0.19045.5796, product `Wine 11.22`, 2026 copyright, internal translation
0409/04b0; its PE leaf remains neutral. Version fields are not normalized.

The wrapper itself imports nothing. Native OS `oleaut32` supplies
`LoadTypeLibEx` and the `ITypeLib`/`ITypeInfo` reader; `kernel32` supplies
loading/resource APIs (the consumer also links `ole32`). Those dependencies
are not ported here. The resource describes COM interfaces; it implements
none of their methods and provides no COM server or registration routine.

## Build and reproduction

Run from `/home/neo/dev/mustum` using the existing target-only environment /
bounded runner in [tests/README.md](tests/README.md#running): direct installed
Cargo, seeded `CARGO_HOME` under `target/`, target-local HOME/XDG/temp/prefixes,
no network or toolchain auto-installation. In that environment:

```sh
CARGO_NET_OFFLINE=true cargo xtask stdole32-tlb
CARGO_NET_OFFLINE=true cargo xtask stdole32-tlb --target i686-pc-windows-gnu
```

Outputs: `target/stdole32-runtime/stdole32.tlb` and
`target/stdole32-runtime/i686/stdole32.tlb`. `xtask/src/stdole32_tlb.rs` uses
the shared `data_only_dll` builder: host Rust generates `.res`, `lld-link`
links with `/dll /noentry /nodefaultlib`, then headers, all resource identities
and payload bytes are validated, Wine's stripped flags/checksum applied, and
the result installed. **No Windows Rust `core` or `--build-std` is needed**;
`--build-std` is rejected. Preinstalled `lld-link` is required, not WIDL.

Full live suites using the existing bounded offline runner:

```sh
python3 -B target/phase5-runner/run.py 900 stdole32-doc-live-x64 \
  MPF_STDOLE32_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-stdole32-runtime --test live_runtime_oracle -- --include-ignored --test-threads=1
python3 -B target/phase5-runner/run.py 900 stdole32-doc-live-x86 \
  MPF_STDOLE32_RUNTIME_LIVE=1 MPF_STDOLE32_RUNTIME_TARGET=i686-pc-windows-gnu -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-stdole32-runtime --test live_runtime_oracle -- --include-ignored --test-threads=1
```

The runner sets `MPF_CARGO` to direct installed Cargo. The paired test runs the
builtin first, archives old output, then builds a fresh native wrapper offline.
Both architectures use win64/WoW64 prefixes. See the oracle README for tools,
confinement, time bounds, artifacts and mandatory wineserver kill **and** wait.

## Evidence and normalization limits

| Architecture | Current successful log under `target/phase5-runner/` | Result |
| --- | --- | --- |
| x64 | `stdole32-live-x64-integrated.log` | 6 passed, including baseline and paired |
| x86 WoW64 | `stdole32-live-x86-integrated.log` | 6 passed, including baseline and paired |

These inspected logs record both live tests plus four host oracle checks per
architecture; live suites were not rerun for this documentation update.
Each lane repeats the **163-line** full stdout trace: two cycles of ordinary,
DATAFILE and IMAGE_RESOURCE loads, refcounts/unload, **18 resource-leaf
observations** and **two complete COM inventories**, including cache identity
and descriptor/BSTR/interface release. Expectations come from an independent
IDL semantic model and resource reader, not imports of this generator.
Successful stderr must be exactly four `loaded module: PATH` lines: every path
is verified against the requested module (Windows case-insensitive identity)
**before** replacement with `<MODULE>` for repeated/paired equality. CRLF is
normalized; no other diagnostic lines or metadata are discarded. COM uses
`REGKIND_NONE`; the probe does not register the library.

Full SLTG bytes are compared against independently extracted installed
resources, not an independent second serializer. Only six source-proven
`add_name()` padding bytes may be zeroed: `0xbb3`, `0xbb4`, `0xc93`, `0xc94`,
`0xeb3`, `0xeb4` (two after each of `GUID`, `bstrSource`, `wFlags`). Neighboring
names, NULs, 0xff headers and final initialized padding bytes stay checked;
no whole padding ranges or version fields are masked. All six bytes are
actually zero in the installed and native payloads inspected for this update;
all four x64/x86 payloads are byte-identical without masking.

Live controls cover native-only unmarked reference loading, a meaningful
GUID.Data1 VARTYPE UI4 -> I4 mutation changing exactly one COM row, registration
mutation changing only six leaf reports, corrupt SLTG rejected by the real
reader (`TYPE_E_CANTLOADLIBRARY`, `0x80029c4a`, probe exit 90), wrong HMODULE
and missing native path without fallback. A builtin control binds a mutated
marked copy **read-only over the actual installed file**, after server kill
and wait, proving consumed bytes rather than trusting a reported path; no
installed host file is rewritten. Static mutations also challenge the PE
and resource auditor on installed and fresh images.

This establishes the source-defined x86/x64 data-module contract under Wine,
not native Windows execution, a replacement Automation/COM engine or a general
IDL compiler. **Phase 5 remains incomplete; global coverage completion and
workspace-wide validation are not claimed.**
