# Independent winbio.dll Wine/native oracle

Adapted from committed resutils (`1315387`). Independent C caller-SEH probe and
Rust host harness for Wine **11.22**, source pin
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Expectations derive from cached
spec/winecrt0/loader sources, never runtime/model imports or captured output
used as the expected model.

**Status:** installed baselines and main's fresh-native paired selections
passed on both architectures, all on their **first attempts**. Each paired
selection completed builtin/native API checks, strict complete negatives and
**both 24-case policy matrices**. Integrated host checks: **463 passed**;
portable `--lib`: **4 passed**. Main did not run a full aggregate live suite.
No live failures, confirmations, reruns or diagnostic filtering. The initial
broader portable run **failed** on a missing legacy PE fixture; it is retained
and distinguished from native proof [below](#observed-integrated-evidence).

## Critical source differences

The exact Makefile is only:

```make
MODULE    = winbio.dll
```

There is **no --prefer-native**. Positive API images require **bit 0x10 at
PE + 0x5e CLEAR**; the negative preference mutation **sets** only it. The
ordinary source-default competition (both original bits clear) selects
**builtin**, regardless of the native candidate's own bit.

All **74 exports** are named unknown-signature raising **CODE** stubs. Literal
source ordinal order is nonalphabetical and must not be inferred from the PE
name table. The spec starts exactly:

```text
1 stub WinBioNotifyPasswordChange
2 stub _BioLogonIdentifiedUser

@ stub WinBioAcquireFocus
```

Ordinal 2 is **named**, not NONAME; its single leading underscore is part of
the exact exported and exception-payload identity. Automatic ordinals continue
3–74, ending at `WinBioWait`. The independent `expected_spec()` retains the
explicit first two ordinals, blank line and remaining `@ stub` syntax. Live
setup checks this and the full inventory against the pinned source.

No module C/resources/TLS/logger. Exactly two runtime imports, both from
kernel32: `DisableThreadLibraryCalls` and `RaiseException`. Default winecrt0
BOOL entry calls the former only for exact attach reason 1, ignores its result
and reserved pointer, and returns low BOOL 1. Attach preserves backend
last-error; nonattach preserves incoming last-error. No biometrics backend is
expected or allowed in probe imports.

### All ten checked SHA-256 pins

Live setup verifies these before Wine execution:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/winbio/Makefile.in` | `724be6f24359c78a5426e97da9e07b46f3f67126f87c5334130c992f624b3eb4` |
| `dlls/winbio/winbio.spec` | `9a07d9890e613b650d380ef410c6fc1069bbb93a58b0bb9c0cc70e047af9c089` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

## Inventory capacity and ordinal-aware fixtures

C uses a count-sized `unsigned char seen[ARRAY_COUNT(stubs)]`, with checked
indices/duplicates and per-element completeness: no 64-bit mask or ordinal
shifts. A silent automatic guarded self-check marks indices **62/63/64/73**
independently, checks every element including the gap, rejects repeated marks
and invalid **74/75/65535** without writes, then completes all 74 elements and
checks guards.

| Boundary ordinal | Exact name |
| --- | --- |
| 63 | `WinBioRemoveCredential` |
| 64 | `WinBioSetCredential` |
| 65 | `WinBioSetMSACredential` |
| 74 | `WinBioWait` |

PE32/PE32+ mutation fixtures contain all 74 names. Name pointers start at
**576**, ordinal WORDs at **872**, strings at **1,020**. Synthetic strings
occupy **1,761 bytes**; rounded image size is **3,072 bytes**. Explicit assertions
check disjoint headers/tables/strings plus section/image bounds.

Synthetic **ordinal three** becomes `AardvarkControl`, preserving the real
underscore-prefixed ordinal two at the end of the sorted name table. The
ordinal-one mutation must change only `WinBioNotifyPasswordChange`'s initial
**W → X**, not the alphabetically first entry. Regressions check ordinal two
and boundaries 63/64/65/74 for correct WORDs, name RVAs and exact strings, plus
late-table duplicate ordinal-one rejection. Missing ordinal one and already-
mutated names are rejected. Separate model helpers check explicit ordinals
1/2, six calls/two retries per export, boundary coverage and exact underscore
identities. The C probe also rejects stripped, doubled and decorated aliases:
`BioLogonIdentifiedUser`, `__BioLogonIdentifiedUser`, `_BioLogonIdentifiedUser@0`.

## Complete API/entry/SEH contract

Each lane runs **two identical full probes**, each matching **3,422 stdout
lines** constructed by the independent source model:

- Ordinary `LoadLibraryA`, checked absolute mapped path, correct architecture,
  console subsystem 6.0/OS 4.0, IMAGE_DLL and nonexported executable entry.
  Prefer-native clear; no resource/TLS/bound/delay/CLR directories. Supported
  512/4096 alignment is checked but not printed in comparison traces.
- Exactly 74 named direct ordinal executable exports, no holes/forwarders/entry
  aliases, including named ordinals 1 and 2. Twelve missing names and ordinals
  **0, 75, 65535**. Exactly two resolved kernel32 imports. Real loader
  registration, process-attach and no-thread-call flags.
- **2,880 guarded entry cases:** six instances × five reserved pointers × eight
  reasons × four backend BOOLs × three loads. Reversible IAT hook checks exact
  full-width instance, attach-only dispatch, result 1 independent of backend
  BOOL, last-error, unchanged buffers, SP and automatic guards.
- **444 stub catches + one local positive control = 445 catches**, through real
  nested automatic caller `__try`/`__finally`/`__except` frames and stack guards.
  Check restored SP, abnormal-finally, continuation, persistent strings after
  stack clobbering and post-unwind process/DLL usability. Only result storage
  is static (x86 `_chkstk` avoidance); caller SEH frames/guards stay automatic.
  No VEH/longjmp/ExitProcess success adapter or invented stub signatures.
- Every export is called six times by name/ordinal across the lifecycle,
  including **148 retry cases**. RaiseException IAT hook returns twice with
  identical argument-array/string pointers, then genuinely raises on call 3.
  Check `80000100`, noncontinuable flag 1, two persistent strings (`winbio.dll`,
  exact export name, including `_BioLogonIdentifiedUser`). Restore both IATs.
- Repeated-load refcounts, joined worker/no-thread-call state, complete unload
  and loader-registration removal, followed by two reloads.

Initial unwind: catches=297/stubs=296/retry=148/controls=1. Each reload adds
74 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=445 stubs=444 retry=148 controls=1
```

**Every stderr line remains:** **446 x64** (path + 445 dispatcher lines),
**891 x86** (path + 890 transition/caller lines). Check exact names/order/counts,
nonzero address widths and consistent caller. Only the checked module path
becomes `loaded module: <MODULE>` and absolute ASLR PC becomes `<PC>`; caller
module+offset/messages remain exact. CRLF-to-LF is the only other normalization.
Observed offsets: `kernelbase.dll+0004e7dc` (x64), `kernelbase.dll+0004b499` (x86).
Unexpected `safe_close()` or other diagnostic lines are never filtered.

### Strict complete negative outputs

All mutations require exit 91, entire source-derived stdout prefixes and full
stderr, not matching substrings. Last-error remains raw canonical decimal u32.
Corrupted payload requires original positive-control and
`Xinbio.dll.WinBioNotifyPasswordChange` dispatchers (doubled on x86), then the
complete payload assertion/failure. Adversarial helpers reject extra output,
late assertions, wrong paths/reasons, malformed last-error, missing newline,
wrong/missing/reordered diagnostics and unknown controls.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| prefer-native SET | 0 | 2 | 2 |
| altered entry | 78 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered payload | 1,041 | 5 | 7 |
| missing explicit native path | 0 | 1 | 1 |

Missing-native validator requires exit 91, empty stdout and exactly
`winbio failure: ordinary LoadLibraryA (last-error=126)\n`; a dedicated
adversarial helper rejects wrong status, extra output/late assertion and wrong
or malformed errors. No fallback. An unmarked installed copy must reproduce
all 3,422 stdout and 446/891 stderr lines under native-only loading; this is
reference evidence, not a fresh-native implementation pass.

Marked builtin mutations overlay the **actual installed Wine file** read-only,
only after kill **AND** wait, rather than trusting a marked target copy that
may redirect to unchanged bytes. Native mutations parse PE RVAs, never Wine
code offsets. Probe import allowlisting accepts explicit OS/CRT DLLs only;
helpers reject winbio, winbioext/winbiosrvc/advapi32/netapi32/ws2_32, unknown and
duplicate DLLs. Actual imports are kernel32 + eight explicit UCRT API sets;
x86 additionally msvcrt `_except_handler3`. No target or biometric backend imports.

## Full 24-case real policy matrix

Builtin bit clear/set × native candidate bit clear/set × six orders per lane:

| Order | Builtin bit CLEAR (source) | Builtin bit SET (mutation) |
| --- | --- | --- |
| default / LO_DEFAULT | builtin | native |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

Candidate bit is independently observed but does not control selection. The
ordinary both-clear/default case has a dedicated helper and selects builtin.
Do not weaken the API positive clear-bit contract for artificial policy cases.
Install the regular native competitor only in the private prefix's recognized
system32 (x64) or syswow64 (x86), avoiding the app-local no-version heuristic.
Default removes WINEDLLOVERRIDES; explicit orders use `winbio=...`, disabled
`winbio=`. No WINEDLLPATH/global registry writes; audit fresh prefix overrides.
Canonical ancestors and unlink-before-create protect installed links. Overlay
the real installed builtin read-only and kill **AND** wait every case,
including failures, before changing either competitor.

Winner proof combines mapped builtin marker/classification and FNV-1a64 of the
mapped 64-byte DOS header, not pathname alone. Separate 16-byte reserved-field
tags: `MPF-WINBIO-NAT01` / `MPF-WINBIO-BLT01`. Reference and fresh-native
matrices passed on both architectures, each observing
**10 native / 10 builtin / 4 disabled**. Fingerprints were
`native=46b8aeca98c6e51e`, `builtin=c8c56c4c5411917b`; expectations are computed
from actual competitor bytes, not these recorded values.

## Safety, compilation and retained evidence

Every Wine command, including version/init/kill/wait, uses unchanged mandatory
`mpf-vga-runtime/tests/data/sandbox.rs`: timeout/bwrap, private cleared
environment/network, read-only host except target, target-local HOME/cache/
temp/shm, masked run, minimal devices and null stdin. Cleanup always attempts
kill **and** wait after failures. The earlier standalone-baseline audit
confirmed **6 API + 26 policy kill/wait pairs per architecture**, **64 pairs
total for those baselines**, not pairing totals. A **4 GiB free-space guard** runs
before large prefix/build writes.

Pre-build archival checks canonical target/work/output ancestors and rejects
symlinks/nonregular output, escapes and all archive collisions before rename.
RAII fixtures remain under real repo target and verify byte preservation,
ancestor aliases, work escapes and regular/nonregular/symlink collisions.

C uses strict Clang `-fms-extensions -std=c11 -O1` warnings and matching MinGW GCC
link `--fatal-warnings`. x64 uses GNU Windows directly. x86 preprocesses GNU
Windows headers, compiles as MSVC ABI, removes only optional `.sxdata` metadata,
and links a tiny msvcrt `_except_handler3` import library. Real SEH registration,
scope and unwind code is not patched.

Earlier standalone validation used bounded `target/phase5-runner/run.py` and
direct installed rustc/clippy-driver, with no Cargo or fresh-native build at
that stage. Historical counts remain unchanged:

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `winbio-oracle-compile.log` | rustc `--test -D warnings`: pass |
| `winbio-oracle-helpers.log` | 23 passed, 2 ignored, 0 failed |
| `winbio-oracle-clippy.log` | strict `-D warnings`: pass |
| `winbio-oracle-fmt-check.log` | owned Rust files only: pass |
| `winbio-baseline-x64.log` | first run pass, 42.83 s |
| `winbio-baseline-x86.log` | first run pass, 44.26 s |
| `winbio-evidence-audit.log` | source pins/inventory/traces/named 1+2/clear-bit policy/imports/cleanup audit: pass |

Artifacts below `target/winbio-runtime-live-oracle/`:

- [x64 `baseline-2-1797524259494965511/`](../../../target/winbio-runtime-live-oracle/baseline-2-1797524259494965511/)
- [x86 `baseline-2-1797524308344268878/`](../../../target/winbio-runtime-live-oracle/baseline-2-1797524308344268878/)

Each retains source hashes, installed reference, compiler/link/import audit,
independent expected trace, `builtin/` raw/normalized probes and controls,
`policy-reference/` all 24 expected/observed cases/fingerprints, invocations,
statuses and kill/wait logs. Installed reference sizes: **53,520 x64 bytes**
(DllCharacteristics `0x160`) and **45,337 x86** (`0x140`), bit 0x10 clear on both.
Initialization/cleanup/compiler streams remain separate retained artifacts.

## Observed integrated evidence

Inspected retained logs below `target/phase5-runner/`, without new Wine,
builds or Rust tests for this documentation update:

| Log | Observed result |
| --- | --- |
| [`winbio-live-x64-paired.log`](../../../target/phase5-runner/winbio-live-x64-paired.log) | **1 passed**, 24 filtered, 86.12 s; first attempt |
| [`winbio-live-x86-paired.log`](../../../target/phase5-runner/winbio-live-x86-paired.log) | **1 passed**, 24 filtered, 93.69 s; first attempt |
| [`winbio-host-integrated.log`](../../../target/phase5-runner/winbio-host-integrated.log) | **463 passed**: 3 runtime + 23 oracle helpers + 433 xtask unit (16 winbio builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`winbio-clippy-integrated.log`](../../../target/phase5-runner/winbio-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`winbio-model-lib.log`](../../../target/phase5-runner/winbio-model-lib.log) | Portable `--lib`: **4 passed**, not native ABI/SEH proof |
| [`winbio-model-contract.log`](../../../target/phase5-runner/winbio-model-contract.log) | **FAILED**: 4 library passes, then legacy `export_inventory`: 0 passed / 1 failed, missing fixture |

The failed legacy test is
`x86_and_x86_64_images_have_the_same_complete_ordinal_inventory`; its required
`target/oracle/prefix/drive_c/windows/syswow64/winbio.dll` is missing. The test
and fixture requirements were not changed or removed. The later `--lib` pass
is a narrower selection, **not a repaired legacy integration run**. The new
native oracle reads installed Wine references independently of `target/oracle`.

Paired artifacts below `target/winbio-runtime-live-oracle/`:

- [x64 `paired-5-1797524914753254636/`](../../../target/winbio-runtime-live-oracle/paired-5-1797524914753254636/)
- [x86 `paired-12-1797524917727893338/`](../../../target/winbio-runtime-live-oracle/paired-12-1797524917727893338/)

Each retains `paired-summary.txt`, successful fresh build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`. Both API lanes match twice against the independent
3,422-line source-derived stdout and 446/891-line complete normalized stderr;
all strict negatives and both 24-case matrices passed. Raw/expected output,
source pins, paths, fingerprints, mutations and kill/wait evidence remain.
Fresh candidates match current standalone outputs byte-for-byte. Main ran only
`native_winbio_matches_wine`, **not the full aggregate live suite**; the 23 host
helpers were exercised separately. Baselines and pairs had no live failures,
confirmations or reruns, and no diagnostics were suppressed.

Independent [native PE/source review](../../../target/phase5-runner/winbio-review-native-pe.log)
passed; [retained-baseline replay](../../../target/phase5-runner/winbio-review-retained-baselines.log)
passed **24 tests** (23 helpers + offline replay), 2 live ignored; independent
[retained-consumption audit](../../../target/phase5-runner/winbio-review-retained-consumption.log)
also passed. These offline reviews are not new live runs.

## Main-owned fresh-native integration

The focused paired test completed builtin API/policy, archived old output,
built a fresh DLL, completed native API/policy and compared entire traces.
[Bounded reproduction commands](../PORTING.md#native-pairing-reproduction-and-limits)
select only that test, which already includes its own baseline.

- Opt in: `MPF_WINBIO_RUNTIME_LIVE=1`.
- `MPF_WINBIO_RUNTIME_TARGET` defaults to `x86_64-pc-windows-gnu`; x86 uses
  `i686-pc-windows-gnu` plus `MPF_WINBIO_RUNTIME_BUILD_STD=1`.
- Select only `native_winbio_matches_wine`: it includes its own baseline and
  both complete policy matrices. Avoid duplicate clean standalone baselines.
- Direct installed `MPF_CARGO` builds via
  `cargo run --locked --offline -p xtask -- winbio-dll --target TRIPLE`, with
  `--build-std` for x86.
- Fresh regular unmarked outputs: `target/winbio-runtime/winbio.dll` or
  `target/winbio-runtime/i686/winbio.dll`, preference bit clear.

Leave build-std unset for x64, which rejects that opt-in. Use the existing
bounded target-only runner and mandatory Wine sandbox even for cleanup; never
invoke Wine unsandboxed. No full aggregate live suite, legacy portable
integration success, native Windows, functioning biometrics or workspace-wide
validation is claimed. **Phase 5 remains incomplete**: evidence covers the
pinned source-defined stub/entry/loader contract only.
