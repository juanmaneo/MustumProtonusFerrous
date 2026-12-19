# Independent `d3d8thk.dll` Wine/native oracle

Independent C caller-SEH/resource probe and Rust host harness. Wine **11.22**,
source pin **`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`**. No production
runtime, resource builder or portable model is imported for expectations;
captured output is never promoted to the expected model.

**Status:** focused builtin/fresh-native pairs passed on x86/x64. x64 passed on
the first attempt; x86 passed an unchanged full confirmation after the first
attempt strictly rejected an extra Wine `safe_close()` diagnostic. Integrated
host tests: **569 passed**; strict Clippy passed. The eight-DLL regression passed
**730 runtime/builder/helper tests** and **34 portable-model tests**. Main did
not run a full aggregate live suite. The separate legacy portable test returned
early because `target/oracle` is absent; it is not live proof.

## Pinned source contract

```make
MODULE    = d3d8thk.dll

VER_FILEDESCRIPTION_STR = "Wine d3d8thk"
VER_PRODUCTVERSION      = 5,3,2600,5512
```

All 56 spec rows are named `@ stub` exports, with automatic ordinals 1–56 in
this exact order:

```text
OsThunkD3dContextCreate                 OsThunkD3dContextDestroy
OsThunkD3dContextDestroyAll             OsThunkD3dDrawPrimitives2
OsThunkD3dValidateTextureStageState     OsThunkDdAddAttachedSurface
OsThunkDdAlphaBlt                       OsThunkDdAttachSurface
OsThunkDdBeginMoCompFrame               OsThunkDdBlt
OsThunkDdCanCreateD3DBuffer             OsThunkDdCanCreateSurface
OsThunkDdColorControl                   OsThunkDdCreateD3DBuffer
OsThunkDdCreateDirectDrawObject         OsThunkDdCreateMoComp
OsThunkDdCreateSurface                  OsThunkDdCreateSurfaceEx
OsThunkDdCreateSurfaceObject            OsThunkDdDeleteDirectDrawObject
OsThunkDdDeleteSurfaceObject            OsThunkDdDestroyD3DBuffer
OsThunkDdDestroyMoComp                  OsThunkDdDestroySurface
OsThunkDdEndMoCompFrame                 OsThunkDdFlip
OsThunkDdFlipToGDISurface               OsThunkDdGetAvailDriverMemory
OsThunkDdGetBltStatus                   OsThunkDdGetDC
OsThunkDdGetDriverInfo                  OsThunkDdGetDriverState
OsThunkDdGetDxHandle                    OsThunkDdGetFlipStatus
OsThunkDdGetInternalMoCompInfo          OsThunkDdGetMoCompBuffInfo
OsThunkDdGetMoCompFormats               OsThunkDdGetMoCompGuids
OsThunkDdGetScanLine                    OsThunkDdLock
OsThunkDdLockD3D                        OsThunkDdQueryDirectDrawObject
OsThunkDdQueryMoCompStatus              OsThunkDdReenableDirectDrawObject
OsThunkDdReleaseDC                      OsThunkDdRenderMoComp
OsThunkDdResetVisrgn                    OsThunkDdSetColorKey
OsThunkDdSetExclusiveMode               OsThunkDdSetGammaRamp
OsThunkDdSetOverlayPosition             OsThunkDdUnattachSurface
OsThunkDdUnlock                         OsThunkDdUnlockD3D
OsThunkDdUpdateOverlay                  OsThunkDdWaitForVerticalBlank
```

The two-column display is only compact documentation; `d3d8thk.spec` and the
production definitions define one row per ordinal. Spec order and sorted PE name
order are checked separately. There are no NONAME exports, forwarders, data
exports or module C/logger/Direct3D backend.

Every stub repeatedly calls imported
`RaiseException(0x80000100, 1, 2, [module, function])` if it returns. Both
arguments are persistent string pointers. The distinct default BOOL entry
calls `DisableThreadLibraryCalls` only for exact attach reason 1, ignores
backend failure/reserved, and returns TRUE. Runtime imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`. Positive images require
prefer-native bit **0x10 CLEAR** at PE + 0x5e; the negative control sets only it.
Exact characteristics are **0x160 x64 / 0x140 x86**.

### All 15 checked SHA-256 pins

Setup verifies every cached source before Wine execution:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/d3d8thk/Makefile.in` | `b11931b86070e1d9f33ffcb04871ff0f7aac20deccb70543448641b85c0d4042` |
| `dlls/d3d8thk/d3d8thk.spec` | `13d76ed6c044e40051a90adb60f03917055ce81ae6854086ac5ea087a1576c99` |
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

## Independent exact version resource

`data/resources.rs` constructs all **884 bytes** from `common.ver`,
`ntverp.h.in`, the Makefile tuple and WRC encoding/alignment rules. It never
reads the production RC or obtains expected bytes from an installed image.

Exactly one **RT_VERSION (16) / id 1 / language 0** leaf exists. Version is
**5.3.2600.5512**, description `Wine d3d8thk`, company `Microsoft Corporation`,
internal/original filename `d3d8thk.dll`, product `Wine 11.22`, with pinned Wine
copyright. String-table key **040904B0** and translation **0409/04B0** are
distinct from neutral leaf language. Every fixed DWORD, string/terminator,
container and padding byte is compared. SHA-256:
`3879eebb796c43a0541564a0a66067f5dc52e37b07c8b3e4deb459facc16c05a`.

Source-derived WRC container lengths are **724** at offset 92
(`StringFileInfo`), **688** at offset 128 (string table), and **68** at offset
816 (`VarFileInfo`). Windres already produces these lengths because every child
is DWORD-aligned. Only the three valueless container types at offsets **96, 132,
820** differ (`1 → 0`). The resource section has an 88-byte tree, 884-byte
payload and four zero padding bytes: **976 bytes** total.

Host tests reject tree metadata/extent changes, every individual payload-byte
flip and a one-byte `Wine` → `Xine` description mutation. No metadata is masked.
`data/resources.h` independently enumerates through A/W APIs and checks
Find/FindEx/Enum/Size/Load/Lock/obsolete FreeResource. Guarded `VerQueryValueW`
checks all fixed fields, translation and eight strings without buffer writes.
Normal/datafile/image-resource probes cover handle tags 0/1/2, registration,
refcounts, retained usability, unload and reload: **31 stdout / one path
stderr**, **12 full payload observations**, **9 loads / 9 unloads** per probe.

## API, entry, genuine caller SEH and lifecycle

The C probe audits PE identity, all 56 export slots and sorted names, missing
names/ordinals, two imports, loader registration and the distinct entry. It
invokes exports by name and ordinal with unknown signatures and guarded caller
frames. Genuine `__try`/`__except`/`__finally` checks catching, unwinding,
persistent payloads and continued caller usability. Retry hooks return twice
before genuinely raising; noncontinuable exceptions are not resumed.

Each complete source-derived trace has **3,299 stdout lines**:

- **2,880 entry cases** over initial/reload1/reload2, with backend/incoming
  last-error, exact instance, reserved pointer, guards and stack checks.
- **336 stub calls**: six for each export over the three lifecycle phases.
- **337 catches**: 336 stubs plus one local positive control.
- **112 retry cases**, six loads/unloads and two reloads.

Final summary:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=337 stubs=336 retry=112 controls=1
```

All dispatcher diagnostics are retained: **338 normalized lines x64 / 675
WoW64**, including the loaded-path line. Only the validated module path and
absolute ASLR PC are normalized, plus CRLF → LF. WoW64 retains both 16-hex and
8-hex PC lines. Unexpected `safe_close()` or other output is never filtered.
Presence tracking is count-sized; no 64-bit export mask is used.

Negative controls mutate preference, entry, ordinal-one export name, module
payload, resource handle and version description. Validators compare complete
stdout/stderr and canonical u32 last-error, not substrings. There are **14 strict
negative controls per architecture across both lanes**, plus positive altered-
resource observation proving the mutation was consumed. Missing explicit native
requires empty stdout and exact error **126**. An unmarked installed-reference
copy must also pass under native-only loading; this is reference evidence, not a
fresh-native implementation pass.

## Full 24-case real policy matrix

Each reference and fresh-native lane runs 24 real system-directory cases: six
orders × builtin preference set/clear × candidate preference set/clear. Orders
are `default`, `n`, `n,b`, `b`, `b,n`, disabled (`d3d8thk=`). Default removes
the override.

Default selection depends on the **builtin competitor's bit**, not the
candidate's. Source builtin-clear/default selects builtin; artificial
builtin-set/default selects native. Explicit orders win. Every matrix observes
**10 native / 10 builtin / 4 disabled**. Across two lanes and two architectures,
the audit checked **96 cases**. Winner proof combines mapped marker/classification
with an independent FNV1a64 over the actual raw 64-byte DOS header. Every loaded
winner compares all 884 resource bytes and version queries. Disabled cases
require exact error 126 and empty stderr.

Competition uses recognized system directories, actual installed builtin
read-only overlays, and kill **and wait** between overlays/cases. Marker and
fingerprint checks prevent a pathname-only false positive. Native prefix leaves
are unlinked before create-new so installed symlinks/hardlinks are never
truncated.

## Safety, compile details and evidence

Every Wine/wineserver command uses bounded bubblewrap confinement: read-only
host/source, only repository `target/` writable, target-backed tmp/shm, masked
run, minimal devices, private network, cleared environment and null stdin.
Cleanup never short-circuits: wineserver **kill AND wait** are both attempted
after success/failure. The harness requires at least **4 GiB** free before large
writes and rejects unsafe ancestors, aliases and archive collisions. x86 SEH
compilation uses Clang MSVC-compatible unwinding, objcopy and dlltool with an
absolute target-local temp prefix.

Retained evidence includes all source hashes, installed reference, compile/link/
import audits, independent expected API/resource traces, raw/normalized output,
every control, policy expectations/observations/fingerprints, invocation/status
files and cleanup logs. Successful pairs:

- x64 `target/d3d8thk-oracle-work/paired-5-1797666750887522186/`
- x86 `target/d3d8thk-oracle-work/paired-5-1797666839768694548/`

Each has `paired-summary.txt`, fresh candidate/build status, builtin/native lanes
and both policy matrices. Fresh candidates equal current standalone outputs
byte-for-byte. The independent `d3d8thk-evidence-audit.log` replayed exact
trace/resource/policy checks: **22,449 checks, 0 failures**, **200 sandboxed
Wine/wineserver invocations and 60 kill/wait pairs per successful pair**. It also
verified 56 exports, two runtime imports and 57 complete candidate x64 unwind
records.

## Reproduction and observed integrated evidence

```sh
python3 target/phase5-runner/run.py 900 d3d8thk-live-x64-paired \
  MPF_D3D8THK_RUNTIME_LIVE=1 \
  MPF_D3D8THK_RUNTIME_TARGET=x86_64-pc-windows-gnu -- \
  cargo test --locked --offline -p mpf-d3d8thk-runtime \
  --test live_runtime_oracle native_d3d8thk_matches_wine -- --exact --ignored

python3 target/phase5-runner/run.py 1200 d3d8thk-live-x86-paired-confirm \
  MPF_D3D8THK_RUNTIME_LIVE=1 \
  MPF_D3D8THK_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_D3D8THK_RUNTIME_BUILD_STD=1 -- \
  cargo test --locked --offline -p mpf-d3d8thk-runtime \
  --test live_runtime_oracle native_d3d8thk_matches_wine -- --exact --ignored
```

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `d3d8thk-host-integrated.log` | **569 passed**; 2 live ignored, known hanging watch test excluded |
| `d3d8thk-clippy-integrated.log` | Strict integrated Clippy passed |
| `d3d8thk-build-x64.log`, `d3d8thk-build-x86.log` | Offline native builds passed |
| `d3d8thk-live-x64-paired.log` | **1 passed**, 26 filtered, 54.52 s |
| `d3d8thk-live-x86-paired.log` | **FAILED**, 22.14 s; reference policy `case-b1-n0-n_b` extra diagnostic |
| `d3d8thk-live-x86-paired-confirm.log` | **1 passed**, 26 filtered, 60.62 s |
| `d3d8thk-evidence-audit.log` | Independent retained-artifact audit passed |
| `d3d8thk-eight-dll-final-regression.log` | **730 passed**; 16 live ignored, known hanging watch test excluded |
| `d3d8thk-eight-model-final-regression.log` | **34 passed** across eight portable libraries |

The strict x86 failure had matching expected stdout/process status but this
unexpected stderr line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

Its log and artifacts remain under `d3d8thk-live-x86-paired.log` and
`target/d3d8thk-oracle-work/paired-5-1797666807823669019/`. The failure was not
filtered or relabeled. The unchanged full confirmation passed. Main selected
only `native_d3d8thk_matches_wine`, which internally runs complete
reference/candidate lanes; this is not an aggregate all-live claim.
