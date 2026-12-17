# Independent samlib.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness, adapted from npptools.
Expectations come from Wine **11.22**, pin
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`, never from runtime/model imports or
recorded output used as an expected model.

**Status:** x64 and x86 baselines and focused fresh-native paired tests all
passed on their **first attempts**, with complete API/strict negative controls
and all 24 policy cases per lane. Integrated host validation passed **410 tests**
(including **21 oracle helpers**), portable `--lib` passed **6**, and integrated
xtask/runtime/model Clippy passed. Main ran the **focused paired test only**, not
a full aggregate live suite. See [observed evidence](#actual-integrated-evidence)
and the [native porting contract](../PORTING.md).

## Source contract

`dlls/samlib/Makefile.in` is exactly:

```make
MODULE    = samlib.dll

EXTRADLLFLAGS = -Wb,--prefer-native
```

There is no module C, resource, TLS or module-specific logger. The default
winecrt0 BOOL entry calls `DisableThreadLibraryCalls(instance)` only for exact
reason 1, ignores its return value and the reserved pointer, and always returns
low BOOL 1. Exactly two imports are required, both from kernel32:
`DisableThreadLibraryCalls` and `RaiseException`. No SAM/security backend is
expected or allowed in the independent probe's imports.

All **65 exports** are unknown-signature raising **code**, ordinals 1–65. The
literal spec inventory is independently embedded in C and Rust, and live setup
checks it against the pinned spec. Preserve nonalphabetical source order, notably
`SamChangePasswordUser2`, `SamChangePasswordUser3`, `SamChangePasswordUser` at
ordinals 4–6. Boundary ordinals are:

| Ordinal | Name |
| --- | --- |
| 63 | `SamiSetBootKeyInformation` |
| 64 | `SamiSetDSRMPassword` |
| 65 | `SamiSetDSRMPasswordOWF` |

The positive API image must have **prefer-native bit 0x10 at PE + 0x5e SET**.
The negative preference mutation clears only that bit. Source-default policy
with both original bits set selects **native**; the builtin's bit, not the
candidate's, gates LO_DEFAULT preference.

### More than 64 exports

C presence tracking uses `unsigned char seen[ARRAY_COUNT(stubs)]`, range and
duplicate checks, then per-element completeness checks. There are **no ordinal
bit shifts or mask-width assumptions**. A silent automatic guarded self-check
runs before API/policy loads: mark indices 62/63/64 independently, reject
repeated marks and out-of-range 65/66/65535 without writes, fill all 65 elements,
and verify surrounding guards.

PE32/PE32+ mutation fixtures have 65 name pointers starting at **576**, ordinal
WORDs at **836**, strings at **966**; total size is computed from string lengths
and rounded to 512 (**2,560 bytes** for this fixture). Explicit non-overlap,
header/section and string bounds are asserted. A synthetic ordinal-two
`AardvarkControl` forces ordinal one away from name index 0. Regression checks
only `SamAddMemberToAlias`'s first byte changes **S → X**, missing/duplicate
ordinal one and already-mutated rejection. Boundary 63/64/65 checks verify
correct WORDs, name RVAs and strings, and duplicate ordinal-one rejection even
when the duplicate is late in the sorted name table. Separate model checks
require six calls and two retry cases for each boundary export.

### Checked SHA-256 pins

All ten are checked during live setup, before Wine execution:

| Cached path under `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/samlib/Makefile.in` | `7800790a2ab2ac2a082788a0b742cea3b06495bb4e5b78208fc16735207fec1b` |
| `dlls/samlib/samlib.spec` | `14b021046835d0ea2ab068a45d8939770c90ca05df98219593bdc8714638e50d` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

## API/entry/SEH expectations

Each lane runs **two identical full probes**. Each probe matches **3,359 stdout
lines** constructed from the independent source model:

- Ordinary `LoadLibraryA`, checked absolute mapped path, matching machine,
  console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported executable entry,
  prefer-native set; no resources/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is checked but not printed in comparison traces.
- Exactly 65 direct named ordinal code exports, no holes/forwarders/entry
  aliases; nine missing names and missing ordinals **0, 66, 65535**. Exactly two
  resolved kernel32 imports, real loader registration and attached/no-thread-call
  flags.
- **2,880 entry cases:** six instances × five reserved pointers × eight reasons
  × four backend BOOLs × three loads. DisableThreadLibraryCalls IAT hook checks
  exact attach-only dispatch and full-width instance, low BOOL 1, incoming or
  backend last-error as appropriate, unchanged sentinel buffers, SP and guards.
- **390 stub catches + one local positive control = 391 catches**, through real
  nested automatic `__try`/`__finally`/`__except` frames and stack guards. Check
  restored SP, abnormal-finally, continuation, persistent strings after stack
  clobbering, and usable process/DLL after unwind. Only observation storage is
  static (avoids x86 `_chkstk`); caller SEH frames/guards remain automatic.
- Each export is invoked six times, by name/ordinal and across two reloads.
  **130 retry cases:** RaiseException IAT hook returns twice, requiring the same
  argument array/string pointers, then genuinely raises on call 3. Check
  `80000100`, noncontinuable flag 1, two arguments, `samlib.dll` plus exact export
  name, and restored IAT slots. No VEH/longjmp/ExitProcess success adapter,
  guessed signature, or resumed noncontinuable exception.
- Repeated-load refcounts, joined worker and no-thread-call state, complete
  unload/registration removal and two reloads.

Initial unwind: catches=261/stubs=260/retry=130/controls=1. Each reload adds
65 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=391 stubs=390 retry=130 controls=1
```

**Every positive full-probe stderr line is retained:** **392 x64** (path +
391 dispatcher lines), **783 WoW64** (path + 782 transition/caller lines, with
16-hex then 8-hex PC per exception). Raw and normalized line counts agree.
Validate exact names, order, counts, nonzero address widths and consistent
caller. Only the checked module path becomes `loaded module: <MODULE>` and
absolute ASLR PCs become `<PC>`; module+offset and messages remain exact.
CRLF-to-LF is the only other normalization. Observed retained callers are `kernelbase.dll+0004e7dc` (x64)
and `kernelbase.dll+0004b499` (x86). Unexpected diagnostics, including
`safe_close()`, are never filtered.

### Full negative-output controls

All mutations exit 91. Validate **entire source-derived stdout prefixes and
complete stderr**, not substring acceptance. Last-error remains raw and must
be canonical decimal u32; success-path LoadLibrary last-error is unspecified.
Payload corruption requires exact original positive-control and mutated
`Xamlib.dll.SamAddMemberToAlias` dispatchers (doubled on x86), then the complete
payload assertion and failure line. Host adversarial tests reject unexpected
stdout/stderr, late assertions, wrong paths/reasons, malformed last-error,
unterminated output and malformed/missing/reordered diagnostics.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| preference cleared | 0 | 2 | 2 |
| altered entry | 69 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered payload | 1,032 | 5 | 7 |
| missing explicit native path | 0 | 1 | 1 |

Missing-path stderr is exactly
`samlib failure: ordinary LoadLibraryA (last-error=126)\n`, proving no fallback.
An unmarked installed copy must reproduce the full 3,359 stdout and 392/783
stderr lines under native-only loading; this is a reference control, not a
fresh-native implementation pass.

Marked builtin mutations are overlaid read-only on the **actual installed Wine
file**, only after wineserver kill **AND** wait. A marked target copy alone
could redirect to unchanged bytes. Native mutations use parsed PE RVAs, never
Wine code offsets. The independent probe import allowlist accepts explicit
OS/CRT DLLs only; helpers reject samlib, SAM/security/network backends, unknown
and duplicate imports. Observed probe imports were kernel32 + eight explicit
UCRT API sets, additionally msvcrt `_except_handler3` on x86.

## All 24 real policy cases per lane

Separate C `--policy ORDER` mode competes builtin bit set/clear × candidate bit
set/clear × default/n/n,b/b/b,n/disabled, checking every result:

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

Candidate bit is independently checked but irrelevant to selection. The native
file is installed only into the private prefix's recognized `system32` (x64)
or `syswow64` (x86), avoiding app-local no-version heuristics. Default removes
WINEDLLOVERRIDES; explicit orders use `samlib=...`, disabled uses `samlib=`.
No WINEDLLPATH or global registry writes; audit fresh prefix registry overrides.
Canonical ancestor checks and unlink-before-create protect installed symlinks
or hardlinks. Overlay the marked builtin on the actual installed file and kill
**AND** wait after every case, including failures, before changing bytes.

Winner proof combines mapped builtin marker/classification and FNV-1a64 over
the actual mapped 64-byte DOS header, not reported pathname alone. Distinct
16-byte reserved-field tags are `MPF-SAMLIB-NAT01`/`MPF-SAMLIB-BLT01`.
Observed fingerprints on both reference/native matrices on each architecture:
`native=00d3f4c4b8665cc8`, `builtin=a643f2ae252e52b5`; expectations are derived
from competitor bytes, not these recorded values. Each matrix observed
**10 native, 10 builtin, 4 disabled**. Both-set/default selected native;
builtin-clear/default selected builtin for either candidate bit.

## Confinement, archival and compilation

Every Wine invocation (version, init, probes, cleanup) uses unchanged mandatory
`mpf-vga-runtime/tests/data/sandbox.rs`: bounded timeout/bwrap, private cleared
environment/network, read-only host except repo target, target-local HOME,
caches/temp/shm, masked run, minimal device access and null stdin. Cleanup
always attempts **both kill and wait**, even when an earlier operation fails.
A 4 GiB free-space guard runs before large prefix/build writes. The audit of
the **earlier standalone baselines** found **6 API + 26 policy kill/wait pairs
per architecture** (64 pairs total), not a paired-run total.

Pre-build archival validates canonical real target/work/output ancestors,
rejects output symlinks/nonregular files and any archive collision before
rename. Real-repo-target RAII unit fixtures exercise accepted bytes, ancestor
aliases, work escapes, regular/nonregular/symlink collisions and preservation.

C compile uses Clang `-fms-extensions -std=c11 -O1` with strict warnings and
matching MinGW GCC link `--fatal-warnings`. x64 uses GNU Windows directly.
x86 preprocesses with GNU Windows headers, compiles the result as MSVC ABI,
removes only `.sxdata` metadata, and links a tiny msvcrt `_except_handler3`
import library. Real SEH registration/scope/unwind code is not patched.

## Actual integrated evidence

Retained logs under `target/phase5-runner/`, inspected without rerunning Wine:

| Log | Observed result |
| --- | --- |
| [`samlib-live-x64-paired.log`](../../../target/phase5-runner/samlib-live-x64-paired.log) | **1 passed**, 0 failed, 22 filtered, 84.05 s; first attempt |
| [`samlib-live-x86-paired.log`](../../../target/phase5-runner/samlib-live-x86-paired.log) | **1 passed**, 0 failed, 22 filtered, 92.84 s; first attempt |
| [`samlib-host-integrated.log`](../../../target/phase5-runner/samlib-host-integrated.log) | **410 passed** = 3 runtime + 21 oracle helpers + 382 xtask unit (including 16 samlib builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`samlib-model-contract.log`](../../../target/phase5-runner/samlib-model-contract.log) | Portable `--lib`: **6 passed**, not native ABI/SEH proof |
| [`samlib-clippy-integrated.log`](../../../target/phase5-runner/samlib-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`samlib-review-native-pe.log`](../../../target/phase5-runner/samlib-review-native-pe.log) | Independent PE/source audit passed: all 65 ordinals/payloads/retries, exact imports/preference/checksum, 66 complete x64 unwind records, all x86 stubs PIC and untouched by base relocations |
| [`samlib-review-retained-baselines.log`](../../../target/phase5-runner/samlib-review-retained-baselines.log) | **1 passed**, 23 filtered; offline revalidation of both baselines' complete API/controls/matrices and cleanup, not a new live pairing |

Paired artifacts under `target/samlib-runtime-live-oracle/`:

- [x64 `paired-12-1797521147764177025/`](../../../target/samlib-runtime-live-oracle/paired-12-1797521147764177025/)
- [x86 `paired-8-1797521147775310582/`](../../../target/samlib-runtime-live-oracle/paired-8-1797521147775310582/)

Each has `paired-summary.txt`, successful `build-candidate.status`, fresh DLL,
source hashes, invocations/statuses, `builtin/`, `native/`, `policy-reference/`
and `policy-native/`. Both API lanes match twice against source-derived stdout
and complete diagnostics (3,359 and 392/783 lines per probe); both 24-case policy
matrices match all expected rows/diagnostics. All strict controls above passed
in both lanes. Raw stdout/stderr and cleanup records remain available. Each
`fresh-candidate.dll` matches its standalone output byte-for-byte. These are
**focused paired passes plus separately tested host helpers**, not a full
aggregate live-suite run. There were **no samlib live failures or reruns**.

### Historical standalone evidence and scratch failures

Before integration, validation used bounded `target/phase5-runner/run.py` and
direct installed rustc/clippy-driver, without Cargo or lockfile changes:

| Runner log under `target/phase5-runner/` | Result |
| --- | --- |
| `samlib-oracle-compile.log` | rustc `--test -D warnings`: pass |
| `samlib-oracle-helpers.log` | 21 passed, 2 ignored, 0 failed |
| `samlib-oracle-clippy.log` | strict Clippy `-D warnings`: pass |
| `samlib-oracle-fmt-check.log` | owned Rust files only: pass |
| `samlib-baseline-x64.log` | first run pass, 29.24 s |
| `samlib-baseline-x86.log` | first run pass, 30.71 s |
| `samlib-evidence-audit.log` | scratch audit failed: assumed probe imports were only kernel32/msvcrt |
| `samlib-evidence-audit-corrected.log` | read-only retained-evidence audit passed after correcting scratch assertion for explicit UCRT imports |

The initial scratch audit failure is retained. It was not a Wine/oracle
failure; no expectations/import allowlist were weakened and no baseline was
rerun. No unexpected Wine diagnostics occurred in the checked probe/policy
traces. Raw initialization/cleanup/compiler streams are retained separately.

Reviewer scratch compilation also first failed in
[`samlib-review-replay-compile.log`](../../../target/phase5-runner/samlib-review-replay-compile.log):
the copied replay harness's relative `include_str!` could not find
`target/samlib-independent-review/data/samlib-runtime-oracle.c`.
[`samlib-review-replay-compile-fixed.log`](../../../target/phase5-runner/samlib-review-replay-compile-fixed.log)
retains the successful compile's empty output; the subsequent retained-baseline
replay passed as recorded above. This was a scratch path error, not an oracle
or Wine failure, and required no new Wine run. Both scratch failure logs remain
unmodified; no production expectation or diagnostic was weakened or filtered.

Earlier standalone baseline artifacts under `target/samlib-runtime-live-oracle/`:

- x64: `baseline-2-1797520487933233514/`
- x86: `baseline-2-1797520522822180224/`

Each has raw source hashes, installed reference, compiler/link/import audit,
independent expected trace, `builtin/` raw/normalized probes and all controls,
`policy-reference/` all 24 expected/observed cases, fingerprints, invocations,
statuses and kill/wait evidence. Installed reference sizes were **49,424 x64**
(DllCharacteristics `0x170`) and **45,337 x86** (`0x150`), both bit 0x10 set.

## Running and native integration

From `/home/neo/dev/mustum`, use the existing bounded runner below. It supplies
`MPF_CARGO` as a direct installed Cargo binary, seeded offline state and
target-only writable paths. These are reproduction commands, not additional
runs performed for this documentation update. Use fresh labels to preserve
existing logs. Helpers run without Wine (**21 passed, 2 live ignored**):

```sh
python3 -B target/phase5-runner/run.py 90 samlib-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-samlib-runtime --test live_runtime_oracle
```

Each focused paired test already includes a complete installed baseline, fresh
build, native API lane and both policy matrices; do not separately rerun the
standalone baseline just to pair. Opt-in is `MPF_SAMLIB_RUNTIME_LIVE=1`; target
defaults to `x86_64-pc-windows-gnu`. x86 requires
`MPF_SAMLIB_RUNTIME_TARGET=i686-pc-windows-gnu` and
`MPF_SAMLIB_RUNTIME_BUILD_STD=1`; leave build-std unset on x64 (1 is rejected).

```sh
python3 -B target/phase5-runner/run.py 900 samlib-doc-paired-x64 \
  MPF_SAMLIB_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-samlib-runtime --test live_runtime_oracle \
  native_samlib_matches_wine -- --ignored --exact --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 samlib-doc-paired-x86 \
  MPF_SAMLIB_RUNTIME_LIVE=1 MPF_SAMLIB_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_SAMLIB_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-samlib-runtime --test live_runtime_oracle \
  native_samlib_matches_wine -- --ignored --exact --test-threads=1 --nocapture
```

The paired builder runs `cargo run --locked --offline -p xtask -- samlib-dll
--target TRIPLE`, adding `--build-std` on x86. Fresh regular unmarked outputs are
`target/samlib-runtime/samlib.dll` and `target/samlib-runtime/i686/samlib.dll`.
See [offline build requirements and confinement](../PORTING.md#offline-build-and-confinement)
for installed Rust core/source/vendor, MinGW tools and sandbox prerequisites;
no network, unsandboxed Wine or writes outside target are permitted.

This proves the pinned source-defined stub/entry/loader contract, **not working
SAM/account/password/security APIs**. Native Windows, legacy portable live
success, workspace-wide validation and global coverage are not claimed;
**Phase 5 remains incomplete**.
