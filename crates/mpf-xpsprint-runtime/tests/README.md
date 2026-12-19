# Independent `xpsprint.dll` Wine/native oracle

Independent C caller-SEH/resource probe and Rust host harness. Wine **11.22**, source
pin **`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`**. No production runtime, resource
builder or portable model is imported for expectations; captured output is never
promoted to the expected model.

**Status:** focused builtin/fresh-native pairs passed on x86/x64 after unchanged
confirmations. The first x64 and first two x86 attempts strictly failed on extra
Wine `safe_close()` diagnostics. All failed logs/artifacts remain retained. Integrated
independent host tests: **536 passed**; strict Clippy passed. Main did not run a full
aggregate live suite. The separate legacy oracle test still requires absent
`target/oracle/wine-build/wine`; its initial failure is retained below.

## Pinned source contract

```make
MODULE = xpsprint.dll

EXTRADLLFLAGS = -Wb,--prefer-native

VER_FILEDESCRIPTION_STR = "Wine XPS Print dll"
VER_PRODUCTVERSION      = 7,0,6002,18363
```

```text
3 stub @
5 stub @

@ stub DllMain
@ stub StartXpsPrintJob1
@ stub StartXpsPrintJob
```

The export base is **3**, with five code slots and three sorted PE names. Ordinals
3 and 5 are NONAME and pass literal integer exception arguments. Named ordinal 4
`DllMain` always passes a persistent name pointer, including ordinal lookup; it is
a raising export, not the successful default loader entry. Named ordinals 6 and 7
likewise pass pointers. `tools/winebuild/import.c` and `libs/winecrt0/stub.c` define
this distinction. Every stub repeatedly calls imported
`RaiseException(0x80000100, 1, 2, [module, function])` if it returns.

The distinct default BOOL entry disables thread notifications only for exact attach
reason 1, ignores backend failure/reserved, and returns TRUE. Runtime imports are
exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`. Positive images
require prefer-native bit **0x10 SET** at PE + 0x5e; the negative control clears it.

### All 16 checked SHA-256 pins

Setup verifies every cached source before Wine execution:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/xpsprint/Makefile.in` | `44a2cee5cf71cbafe859e8b07cc61e04a21fa8bfbb9e8925a6e1ded642d655b5` |
| `dlls/xpsprint/xpsprint.spec` | `77b7e703b4f92ba7d1d0a6f2963e76ef87d2d413153b676bf80f051200a8e371` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |
| `include/common.ver` | `912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0` |
| `include/ntverp.h.in` | `a074483cfd35210216b27a4c61f25836687155e5a697d4dca68e6c42c74fe0c0` |
| `include/verrsrc.h` | `9f65715106cf02a4635a900be64971e1b442e91b1597132701f29d12038fbe0b` |
| `tools/makedep.c` | `40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50` |
| `tools/wrc/genres.c` | `cd347870e341ebdd27a8142b4e21fd91e83ed85f59c1532df3d9b283c12c4666` |
| `dlls/ntdll/exception.c` | `8482b84eb5cfb69ec0d574f8ca8448100a299dddd030f19b735cb2c0ac67ea8b` |

## Independent exact version resource

`data/resources.rs` constructs all **912 bytes** from `common.ver`, `ntverp.h.in`,
the Makefile tuple and WRC encoding/alignment rules. It never reads the production
RC or obtains expected bytes from an installed image.

Exactly one **RT_VERSION (16) / id 1 / language 0** leaf exists. Version is
**7.0.6002.18363**, description `Wine XPS Print dll`, company `Microsoft Corporation`,
internal/original filename `xpsprint.dll`, product `Wine 11.22`, with pinned Wine
copyright. String-table key **040904B0** and translation **0409/04B0** are distinct
from neutral leaf language. Every fixed DWORD, string/terminator, container and
padding byte is compared. SHA-256:
`95b4e494bd8a1ee950740e64b3610314069af4fbf9889c475804b196f7855cc6`.

WRC container lengths are **752** at offset 92 and **716** at offset 128; windres
produces 750/714. Three valueless container types also differ. Host tests reject
tree metadata/extent changes, every individual payload-byte flip and a one-byte
`Wine` → `Xine` description mutation. No metadata is masked.

`data/resources.h` independently enumerates through A/W APIs and checks
Find/FindEx/Enum/Size/Load/Lock/obsolete FreeResource. Guarded `VerQueryValueW`
checks all fixed fields, translation and eight strings without buffer writes.
Normal/datafile/image-resource probes cover handle tags 0/1/2, registration,
refcounts, retained usability, unload and reload: **31 stdout / one path stderr**,
**12 full payload observations**, **9 loads / 9 unloads** per probe.

## API, entry, genuine caller SEH and lifecycle

The C probe audits PE identity, all five export slots, three sorted names, missing
names/ordinals, two imports, loader registration and the distinct entry. It invokes
exports by name and ordinal where permitted, with unknown signatures and guarded
caller frames. Genuine `__try`/`__except`/`__finally` checks catching, unwinding,
persistent payloads and continued caller usability. Retry hooks return twice before
genuinely raising; noncontinuable exceptions are not resumed.

Each complete source-derived trace has **2,940 stdout lines**:

- **2,880 entry cases** over initial/reload1/reload2, with backend/incoming last-error,
  exact instance, reserved pointer, guards and stack checks.
- **26 stub calls**: four for each ordinal-only export and six for each named export.
- **29 catches**: 26 stubs plus one named and two ordinal local positive controls.
- **Eight retry cases**, three local controls, six loads/unloads and two reloads.

All dispatcher diagnostics are retained: **30 normalized lines x64 / 59 WoW64**.
Only the validated module path and absolute ASLR PC are normalized, plus CRLF → LF.
WoW64 retains both 16-hex and 8-hex PC lines. Unexpected `safe_close()` or other
output is never filtered.

Negative payload controls inject a pointer where ordinal 3 requires literal 3,
literal 5 where ordinal 3 is expected, and literal 4 where named `DllMain` requires
a pointer. They must fail without dereferencing invalid ordinal payloads. Additional
controls mutate preference, entry, export name, module payload, resource handle and
version description. Validators compare complete stdout/stderr and canonical u32
last-error, not substrings. Missing explicit native requires empty stdout and exact
error **126**.

## Full 24-case real policy matrix

Each reference and fresh-native lane runs 24 real system-directory cases: six orders
× builtin preference set/clear × candidate preference set/clear. Orders are
`default`, `n`, `n,b`, `b`, `b,n`, disabled (`xpsprint=`). Default removes the
override; `xpsprint=default` is invalid.

Default selection depends on the **builtin competitor's bit**, not the candidate's.
Source builtin-set/default selects native; builtin-clear/default selects builtin.
Explicit orders win. Every matrix observes **10 native / 10 builtin / 4 disabled**.
Winner proof combines mapped marker/classification with an independent FNV1a64 over
the actual raw 64-byte DOS header. Every loaded winner compares all 912 resource
bytes and version queries. Disabled cases require exact error 126 and empty stderr.

Competition uses recognized system directories, actual installed builtin read-only
overlays, and kill **and wait** between overlays/cases. Marker and fingerprint checks
prevent a pathname-only false positive. Native prefix leaves are unlinked before
create-new so installed symlinks/hardlinks are never truncated.

## Safety, compile details and evidence

Every Wine/wineserver command uses bounded bubblewrap confinement: read-only
host/source, only repository `target/` writable, target-backed tmp/shm, masked run,
minimal devices, private network, cleared environment and null stdin. Cleanup never
short-circuits: wineserver **kill AND wait** are both attempted after success/failure.
The harness requires at least **4 GiB** free before large writes and rejects unsafe
ancestors, aliases and archive collisions. x86 SEH compilation uses Clang MSVC
compatible unwinding, objcopy and dlltool with absolute target-local temp prefix.

Retained evidence includes all source hashes, installed reference, compile/link/import
audits, independent expected API/resource traces, raw/normalized output, every
control, policy expectations/observations/fingerprints, invocation/status files and
cleanup logs. Successful pairs:

- x64 `target/xpsprint-runtime-live-oracle/paired-5-1797665147475988770/`
- x86 `target/xpsprint-runtime-live-oracle/paired-5-1797665363822351600/`

Each has `paired-summary.txt`, fresh candidate/build status, builtin/native lanes and
both policy matrices. Fresh candidates equal current standalone outputs byte-for-byte.
The independent `xpsprint-evidence-audit.log` replayed exact trace/resource/policy
checks and counted **206 sandboxed Wine/wineserver invocations per successful pair**.

## Observed integrated evidence

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `xpsprint-host-integrated-independent.log` | **536 passed**; 2 live ignored, legacy fixture test and known hanging watch test excluded |
| `xpsprint-clippy-integrated.log` | Strict integrated Clippy passed |
| `xpsprint-live-x64-paired.log` | **FAILED**, 63.51 s; native policy `case-b1-n1-disabled` extra diagnostic |
| `xpsprint-live-x64-paired-confirm.log` | **1 passed**, 26 filtered, 72.14 s |
| `xpsprint-live-x86-paired.log` | **FAILED**, 65.54 s; native policy `case-b1-n0-n_b` extra diagnostic |
| `xpsprint-live-x86-paired-confirm.log` | **FAILED**, 65.44 s; native policy `case-b1-n0-default` extra diagnostic |
| `xpsprint-live-x86-paired-confirm2.log` | **1 passed**, 26 filtered, 85.52 s |
| `xpsprint-evidence-audit.log` | Independent retained-artifact audit passed |
| `xpsprint-seven-dll-final-regression.log` | **682 passed** across seven runtimes/oracle helpers and xtask; 14 live ignored, known hanging watch test excluded |
| `xpsprint-seven-model-final-regression.log` | **28 passed** across seven portable `--lib` targets; `xpsprint` has no lib-unit tests, its 10 integration/model tests are in the 536 host total |

Each strict failure had matching expected stdout/process status but this unexpected
stderr line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

The failures were not candidate API/resource mismatches and were not filtered or
relabeled. Unchanged full confirmations passed. Main selected only
`native_xpsprint_matches_wine`, which internally runs complete reference/candidate
lanes; this is not an aggregate all-live claim.

The initial `xpsprint-host-integrated.log` separately retains legacy
`all_exports_match_live_wine_probes` failing because
`target/oracle/wine-build/wine` does not exist. The independent installed-Wine oracle
does not use that fixture. The legacy test was not deleted or claimed green.
