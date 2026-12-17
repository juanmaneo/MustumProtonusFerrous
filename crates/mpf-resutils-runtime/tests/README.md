# Independent resutils.dll Wine/native oracle

Adapted from committed regapi (`9cb5440`). Independent C caller-SEH probe and
Rust host harness for Wine **11.22**, source pin
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Expected behavior is derived from
cached spec/winecrt0/loader sources, never runtime/model imports or captured
output used as the expected model.

**Status:** installed baselines and focused fresh-native paired tests passed
on both architectures on their **first attempts**, with complete API/strict
controls and all **24 policy cases per lane**. Integrated host validation:
**445 passed**, including **22 oracle helpers**; portable `--lib`: **6 passed**;
integrated xtask/runtime/model Clippy and all three independent reviews passed.
No live failures, confirmations or reruns occurred. Main ran **only the focused
paired selection**, not a full aggregate live suite. See
[observed evidence](#actual-integrated-evidence) and the
[native porting contract](../PORTING.md).

## Source contract and checked pins

The exact cached Makefile is:

```make
MODULE    = resutils.dll
IMPORTLIB = resutils

EXTRADLLFLAGS = -Wb,--prefer-native
```

`IMPORTLIB` requests a build artifact, **not a runtime import**. No module C,
resources, TLS or logger. Exactly two runtime imports, both from kernel32:
`DisableThreadLibraryCalls` and `RaiseException`. Default winecrt0 BOOL entry
calls the former only for exact attach reason 1, ignores its result/reserved
pointer and returns low BOOL 1. Attach preserves backend last-error; nonattach
preserves incoming last-error. No cluster/resource-service backend is expected.

All **71 named exports**, source ordinals **1–71**, are unknown-signature raising
**CODE**, not data/forwarders. The literal inventory is independently embedded
in C and Rust; live setup compares it exactly with the pinned spec. Key identities:

| Ordinal | Name |
| --- | --- |
| 1 | `ClusWorkerCheckTerminate` |
| 63 | `ResUtilSetUnknownProperties` |
| 64 | `ResUtilStartResourceService` |
| 65 | `ResUtilStopResourceService` |
| 71 | `ResUtilVerifyService` |

Positive API images require prefer-native **bit 0x10 at PE + 0x5e SET**.
Negative preference mutation clears only it. Ordinary both-set/default policy
selects native. The builtin's bit, not the candidate's, gates LO_DEFAULT.

Live setup verifies all ten cached SHA-256 pins before running Wine:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/resutils/Makefile.in` | `ea672c90d2075471325ce96a7001084b41651c2e3f6d661c07f7f8cc227142e5` |
| `dlls/resutils/resutils.spec` | `a1b4249bb4a96b30254e58a0efda176417bd43702775c57c4e7363988a276029` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

## Inventory capacity and mutation regressions

C presence tracking uses `unsigned char seen[ARRAY_COUNT(stubs)]`, checked
indices/duplicates and per-element completeness. No 64-bit mask or ordinal
shifts. A silent automatic guarded self-check runs before API/policy loads:
mark indices **62/63/64/70** independently, verify every element including the
gap, reject duplicates and invalid **71/72/65535** without writes, complete all
71 elements and verify guards.

The PE32/PE32+ mutation fixture scales to all 71 strings. Name pointers start
at **576**, ordinal WORDs at **860**, strings at **1,002**. Synthetic fixture
strings occupy **1,893 bytes**; rounded image size is **3,072 bytes**. Explicit
assertions check disjoint headers/tables/strings, section bounds and final
string bounds. Synthetic ordinal two `AardvarkControl` forces ordinal one away
from name-table index 0. The mutation must change only
`ClusWorkerCheckTerminate`'s initial **C → X**, reject missing/duplicate ordinal
one and reject an already-mutated export. Boundary 63/64/65/71 regressions check
WORDs, name RVAs, exact strings, late-table duplicate ordinal-one detection,
six modeled calls and two retry cases for every boundary export.

## Full API/entry/SEH expectations

Each lane runs **two identical full probes**, each matching **3,401 stdout lines**
constructed by the independent Rust source model:

- Ordinary `LoadLibraryA`, checked absolute mapped path, matching architecture,
  console subsystem 6.0/OS 4.0, IMAGE_DLL and nonexported executable entry.
  Require prefer-native set, no resource/TLS/bound/delay/CLR directories and
  exactly 71 direct named ordinal code exports with no holes/forwarders/entry
  aliases. Nine missing names and ordinals **0, 72, 65535**. Exactly two resolved
  kernel32 imports and real loader attached/no-thread-call flags. Supported
  512/4096 alignment is checked but not printed in comparison traces.
- **2,880 guarded entry cases:** six instances × five reserved pointers × eight
  reasons × four backend BOOLs × three loads. Reversible IAT hook verifies
  attach-only dispatch, exact full-width instance, low BOOL 1 regardless of
  backend BOOL, last-error, unchanged buffers, SP and automatic guards.
- **426 stub catches + one local positive control = 427 catches** through real
  nested automatic caller `__try`/`__finally`/`__except` frames and guards.
  Check restored SP, abnormal-finally, continuation, persistent payload after
  stack clobbering and usable process/DLL after unwind. Only observation storage
  is static (x86 `_chkstk` avoidance); real SEH frames/guards remain automatic.
  No VEH/longjmp/ExitProcess success adapter or invented stub signatures.
- Every export is called six times by name/ordinal across the lifecycle,
  including **142 retry cases**. RaiseException IAT hook returns twice, checks
  identical argument-array/string pointers and genuinely raises on call 3.
  Check code `80000100`, noncontinuable flag 1 and two persistent strings
  (`resutils.dll`, exact export name). Restore both IAT hooks.
- Repeated-load refcounts, joined worker/no-thread-call state, complete unload
  and registration removal, then two reloads.

Initial unwind totals: catches=285/stubs=284/retry=142/controls=1. Each reload
adds 71 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=427 stubs=426 retry=142 controls=1
```

**Retain all positive full-probe stderr:** **428 x64 lines** (path + 427
dispatcher lines), **855 WoW64** (path + 854 transition/caller lines, 16-hex then
8-hex PC per exception). Raw and normalized line counts agree. Validate exact
names/order/counts, nonzero address widths and consistent caller. Only the
checked module path becomes `loaded module: <MODULE>` and absolute ASLR PCs
become `<PC>`; caller module+offset and every message remain exact.
CRLF-to-LF is the only other normalization.
Observed offsets: `kernelbase.dll+0004e7dc` (x64), `kernelbase.dll+0004b499` (x86).
Unexpected `safe_close()` or other diagnostics are never filtered.

### Strict complete negative controls

All mutations require exit 91, exact source-derived stdout prefixes and full
stderr, not substring matching. Last-error stays raw and must be canonical
decimal u32. Payload corruption requires exact original positive-control and
`Xesutils.dll.ClusWorkerCheckTerminate` dispatchers (doubled on x86), then the
complete payload assertion/failure. Adversarial helpers reject extra output,
late assertions, wrong paths/reasons, malformed last-error, unterminated output,
wrong/missing/reordered diagnostics and unknown controls.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| prefer-native cleared | 0 | 2 | 2 |
| altered entry | 75 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered payload | 1,038 | 5 | 7 |
| missing explicit native path | 0 | 1 | 1 |

Missing-native must exit 91 with empty stdout and exactly
`resutils failure: ordinary LoadLibraryA (last-error=126)\n`; a dedicated
adversarial helper checks status/output/late-assertion/error-format rejection.
An unmarked installed copy must match all 3,401 stdout and 428/855 stderr lines
under native-only loading. This is reference evidence, not a fresh-native pass.

Marked builtin mutations bind read-only over the **actual installed Wine file**,
only after kill **AND** wait, avoiding redirect to unchanged installed bytes.
Native mutations parse PE RVAs, never Wine code offsets. Probe import audit
allows explicit OS/CRT DLLs only; helpers reject resutils,
clusapi/clres/advapi32/netapi32/ws2_32, unknown and duplicate DLLs. Actual probe
imports: kernel32 + eight explicit UCRT API sets; x86 additionally msvcrt
`_except_handler3`. No target or cluster backend imports.

## Full 24-case real policy competition

Builtin prefer bit set/clear × native bit set/clear × six orders, per lane:

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

Candidate bit is independently observed but does not control selection.
Install the regular native file only in private-prefix recognized system32
(x64) or syswow64 (x86), avoiding the app-local no-version heuristic. Default
removes WINEDLLOVERRIDES; explicit orders use `resutils=...`, disabled
`resutils=`. No WINEDLLPATH/global registry writes; fresh prefix overrides are
audited. Canonical ancestors and unlink-before-create protect installed links.
Read-only overlay the actual installed builtin. Kill **AND** wait every case,
including failures, before changing either competitor.

Winner proof combines mapped builtin marker/classification and FNV-1a64 over
the mapped 64-byte DOS header, not pathname alone. Distinct 16-byte reserved-field
tags are `MPF-RESUTILS-NAT` / `MPF-RESUTILS-BLT`. Both reference/native matrices
on each architecture observed **10 native / 10 builtin / 4 disabled**; fingerprints were
`native=5978379927f5e2e2`, `builtin=63472076f823b2fb`. Expected fingerprints are
computed from actual competitor bytes, not these recorded values. Source
both-set/default selected native; builtin-clear/default selected builtin for
either candidate bit.

## Safety and compilation

All Wine commands, including version/init/kill/wait, use unchanged mandatory
`mpf-vga-runtime/tests/data/sandbox.rs`: timeout/bwrap, private cleared
environment/network, read-only host except repo target, target-local HOME/
cache/temp/shm, masked run, minimal devices and null stdin. Cleanup always
attempts kill **and** wait after failures. Audit of the **earlier standalone
baselines** confirmed **6 API + 26 policy kill/wait pairs per architecture**,
**64 pairs total**, not a paired-run total. The **4 GiB free-space guard** runs
before large prefix/build writes.

Pre-build archival validates canonical target/work/output ancestors and rejects
symlinks/nonregular output, escapes and every archive collision before rename.
RAII unit fixtures live under real repo target and verify byte preservation,
ancestor aliases, work escapes and regular/nonregular/symlink collisions.

C uses strict Clang `-fms-extensions -std=c11 -O1` warnings and matching MinGW GCC
link `--fatal-warnings`. x64 uses GNU Windows directly. x86 preprocesses GNU
Windows headers, compiles as MSVC ABI, removes only optional `.sxdata` metadata
and links a tiny msvcrt `_except_handler3` import library. Real SEH registration,
scope and unwind code is not patched.

## Actual integrated evidence

Retained logs under `target/phase5-runner/`, inspected without rerunning Wine:

| Log | Observed result |
| --- | --- |
| [`resutils-live-x64-paired.log`](../../../target/phase5-runner/resutils-live-x64-paired.log) | **1 passed**, 0 failed, 23 filtered, 80.24 s; first attempt |
| [`resutils-live-x86-paired.log`](../../../target/phase5-runner/resutils-live-x86-paired.log) | **1 passed**, 0 failed, 23 filtered, 87.74 s; first attempt |
| [`resutils-host-integrated.log`](../../../target/phase5-runner/resutils-host-integrated.log) | **445 passed** = 3 runtime + 22 oracle helpers + 416 xtask unit (including 16 resutils builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`resutils-model-contract.log`](../../../target/phase5-runner/resutils-model-contract.log) | Portable `--lib`: **6 passed**, not native ABI/SEH proof |
| [`resutils-clippy-integrated.log`](../../../target/phase5-runner/resutils-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`resutils-review-native-pe.log`](../../../target/phase5-runner/resutils-review-native-pe.log) | Independent PE/source audit passed: all 71 ordinals/payloads/retries, exact imports/preference/checksum, 72 complete x64 unwind records and x86 PIC stubs untouched by base relocations |
| [`resutils-review-retained-baselines.log`](../../../target/phase5-runner/resutils-review-retained-baselines.log) | **23 passed**, 2 live ignored: 22 helpers plus offline replay of both earlier baselines' complete API/controls/matrices and cleanup |
| [`resutils-review-retained-consumption.log`](../../../target/phase5-runner/resutils-review-retained-consumption.log) | Independent source/artifact/mutation/overlay-consumption audit passed; all ten source pins, full probes, genuine policy cases and byte fingerprints checked; no Wine |

Paired artifacts under `target/resutils-runtime-live-oracle/`:

- [x64 `paired-5-1797523755020559066/`](../../../target/resutils-runtime-live-oracle/paired-5-1797523755020559066/)
- [x86 `paired-12-1797523757969883874/`](../../../target/resutils-runtime-live-oracle/paired-12-1797523757969883874/)

Each retains `paired-summary.txt`, successful `build-candidate.status`,
`fresh-candidate.dll`, source hashes, invocations/statuses, `builtin/`, `native/`,
`policy-reference/` and `policy-native/`. Both API lanes match twice against
source-derived stdout and complete normalized diagnostics (**3,401 stdout,
428/855 stderr lines per probe**). All strict controls above pass in both lanes,
and both 24-case matrices match expected results/diagnostics. The builtin lane
also retains the unchanged unmarked-reference control. Each fresh candidate
matches its current standalone output byte-for-byte. Raw streams and kill/wait
records remain available. Retained-evidence reviews are **offline audits, not
new live pairing**. These are **focused paired passes plus separate host/helper
validation**, not a full aggregate live-suite run. There were **no live failures,
confirmations or reruns**, and no diagnostic suppression.

### Earlier standalone evidence

Before integration, oracle validation used bounded `target/phase5-runner/run.py`
and direct installed rustc/clippy-driver, without Cargo or a native candidate
build in that validation:

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `resutils-oracle-compile.log` | rustc `--test -D warnings`: pass |
| `resutils-oracle-helpers.log` | 22 passed, 2 ignored, 0 failed |
| `resutils-oracle-clippy.log` | strict `-D warnings`: pass |
| `resutils-oracle-fmt-check.log` | owned Rust files only: pass |
| `resutils-baseline-x64.log` | first run pass, 29.31 s |
| `resutils-baseline-x86.log` | first run pass, 32.08 s |
| `resutils-evidence-audit.log` | source pins/inventory/traces/imports/cleanup audit: pass |

Artifacts below `target/resutils-runtime-live-oracle/`:

- x64: `baseline-2-1797523009984887970/`
- x86: `baseline-2-1797523044126476336/`

Each retains source hashes, installed DLL, compiler/link/import audit,
independent expected trace, `builtin/` raw/normalized probes and controls,
`policy-reference/` all 24 expected/observed cases/fingerprints, invocations,
statuses and kill/wait logs. Installed references: **49,424 x64 bytes**
(DllCharacteristics `0x170`) and **45,337 x86** (`0x150`), bit 0x10 set on both.
Initialization/cleanup/compiler streams remain separate retained artifacts.

## Running and native integration

From `/home/neo/dev/mustum`, use the existing bounded runner. It supplies direct
installed `MPF_CARGO`, seeded offline Cargo state and target-only writable paths.
These are reproduction commands, not additional runs made for this documentation
update; use fresh labels to preserve logs. Host helpers require no Wine
(**22 passed, 2 live ignored**):

```sh
python3 -B target/phase5-runner/run.py 90 resutils-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-resutils-runtime --test live_runtime_oracle
```

Select only `native_resutils_matches_wine`: it already includes a complete
installed baseline, fresh build, native API lane and both 24-case matrices;
do not duplicate the standalone baseline just to pair. Opt-in is
`MPF_RESUTILS_RUNTIME_LIVE=1`; target defaults to `x86_64-pc-windows-gnu`.
x86 requires `MPF_RESUTILS_RUNTIME_TARGET=i686-pc-windows-gnu` and
`MPF_RESUTILS_RUNTIME_BUILD_STD=1`; leave build-std unset for x64 (1 is rejected).

```sh
python3 -B target/phase5-runner/run.py 900 resutils-doc-paired-x64 \
  MPF_RESUTILS_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-resutils-runtime --test live_runtime_oracle \
  native_resutils_matches_wine -- --ignored --exact --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 resutils-doc-paired-x86 \
  MPF_RESUTILS_RUNTIME_LIVE=1 MPF_RESUTILS_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_RESUTILS_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-resutils-runtime --test live_runtime_oracle \
  native_resutils_matches_wine -- --ignored --exact --test-threads=1 --nocapture
```

The paired builder runs `cargo run --locked --offline -p xtask -- resutils-dll
--target TRIPLE`, adding `--build-std` for x86. Fresh regular unmarked outputs:
`target/resutils-runtime/resutils.dll` and `target/resutils-runtime/i686/resutils.dll`.
See [offline build and confinement](../PORTING.md#offline-build-and-confinement)
for installed Rust core/source/vendor, MinGW tools and sandbox prerequisites.
No downloads, unsandboxed Wine or writes outside target are permitted.

This proves the pinned source-defined stub/entry/loader contract, **not working
cluster/resource-service APIs**. Native Windows, legacy portable live success,
a full aggregate live suite and workspace-wide validation are not claimed.
**Phase 5 remains incomplete**.
