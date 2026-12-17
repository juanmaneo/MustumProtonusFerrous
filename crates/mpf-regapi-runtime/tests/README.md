# Independent regapi.dll Wine/native oracle

Adapted from committed samlib (`535c455`). Independent C caller-SEH probe and
Rust host harness for Wine **11.22**, source pin
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Expectations come from cached
spec/winecrt0/loader sources, never runtime/model imports or captured output
used as the expected model.

**Status:** installed baselines and focused fresh-native paired tests passed
on both architectures on their **first attempts**, with complete API/strict
controls and all **24 policy cases per lane**. Integrated host validation:
**428 passed**, including **22 oracle helpers**; portable `--lib`: **4 passed**;
integrated xtask/runtime/model Clippy and all three independent reviews passed.
No live failures, confirmations or reruns occurred. Main ran **only the focused
paired selection**, not a full aggregate live suite. See
[observed evidence](#actual-integrated-evidence) and the
[native porting contract](../PORTING.md).

## Source-derived contract

Pinned `dlls/regapi/Makefile.in` is exactly:

```make
MODULE    = regapi.dll

EXTRADLLFLAGS = -Wb,--prefer-native
```

No module C/resources/TLS/logger. Exactly two imports, both from kernel32:
`DisableThreadLibraryCalls` and `RaiseException`. Default winecrt0 BOOL entry
calls the former only for exact attach reason 1, preserves its last-error,
ignores its return value and the reserved pointer, and returns low BOOL 1.
Nonattach preserves the incoming last-error. No registry/terminal-services
backend implementation is expected or allowed in probe imports.

All **69 named exports**, ordinals **1–69**, are unknown-signature raising
**CODE**, not forwarders/data. C and Rust independently embed the literal
source order; live setup requires the cached spec to match it exactly.
**The cached regapi inventory is lexically sorted** at this pin. Ordinals still
follow source declaration order, not a separate sorting step.
A synthetic nonalphabetical fixture still verifies name-table/ordinal
independence. Boundary identities include:

| Ordinal | Name |
| --- | --- |
| 1 | `RegBuildNumberQuery` |
| 63 | `RegWinStationQuerySecurityW` |
| 64 | `RegWinStationQueryValueW` |
| 65 | `RegWinStationQueryW` |
| 69 | `WaitForTSConnectionsPolicyChanges` |

The installed/candidate positive API image must have **prefer-native bit 0x10
at PE + 0x5e SET**. Negative mutation clears only it. Source-default policy
with both original bits set selects native. The builtin bit, not the native
candidate's bit, gates LO_DEFAULT preference.

### Inventory tracking and mutation fixtures

C uses `unsigned char seen[ARRAY_COUNT(stubs)]` with bounds/duplicate checks and
per-element completeness, not a 64-bit presence mask or ordinal shifts. A
silent automatic guarded self-check runs before API/policy loads. It marks
indices **62/63/64/68** (ordinals 63/64/65/69), verifies every element including
the unmarked gap, rejects duplicate marks and invalid **69/70/65535** without
writes, completes all 69 elements, and checks guards.

PE32/PE32+ host fixtures scale with all 69 strings. Name pointers start at
**576**, ordinal WORDs at **852**, strings at **990**. The fixture has **1,368
string bytes**, rounded total image **2,560 bytes**. Explicit checks establish
disjoint export headers, tables and strings plus section/image bounds.
Synthetic ordinal two `AardvarkControl` moves ordinal one away from name-table
index 0. Mutation must change only `RegBuildNumberQuery`'s initial **R → X**;
missing/duplicate ordinal one and already-mutated rejection are tested.
Boundary 63/64/65/69 regressions check WORD values, RVAs, exact strings and
late-table duplicate ordinal-one detection. A separate helper checks six
modeled calls, two retries and six dispatcher identities per boundary export.

### Ten checked SHA-256 pins

Live setup checks every file before running Wine:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/regapi/Makefile.in` | `013e2a4a1cce5fdacb53c5ee4d1f9ff224d99ba38d3a28ddfc467c093679a7aa` |
| `dlls/regapi/regapi.spec` | `58469cce5ec29b7cf57f258967ccd61ce3ea82b032cd61568890a65a3c5d7a47` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

## Full API trace and caller SEH

Each lane runs **two identical full probes**, each matching **3,387 stdout
lines** generated by the independent Rust source model:

- Ordinary `LoadLibraryA`, checked absolute mapped path, correct architecture,
  console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported executable entry,
  prefer-native set and no resource/TLS/bound/delay/CLR directories. Supported
  512/4096 alignment is asserted, not printed in comparison traces.
- Exactly 69 direct named ordinal executable exports, no holes/forwarders or
  entry aliases. Nine missing names and missing ordinals **0, 70, 65535**;
  exactly two resolved kernel32 imports. Real loader registration, process
  attach and no-thread-call flags.
- **2,880 guarded entry cases:** six instances × five reserved pointers × eight
  reasons × four backend BOOLs × three loads. Reversible entry IAT hook checks
  exact full-width instance, attach-only dispatch, result 1 independent of
  backend BOOL, last-error, unchanged buffers, SP and automatic guards.
- **414 stub catches plus one local control = 415 catches**, through genuine
  nested automatic caller `__try`/`__finally`/`__except` frames and stack guards.
  Require SP restoration, abnormal-finally, continuation, persistent payload
  after stack clobbering, and post-unwind process/DLL usability. Only result
  observation storage is static (x86 `_chkstk` avoidance); SEH frames/guards are
  automatic. No VEH/longjmp/ExitProcess success adapter or invented signatures.
- All 69 exports are invoked six times by name/ordinal across the lifecycle,
  including **138 retry cases**. RaiseException IAT hook returns twice, checks
  identical argument-array/string pointers, and genuinely raises on call 3.
  Check code `80000100`, noncontinuable flag 1, two persistent strings
  (`regapi.dll`, exact export name). Both IAT hooks are restored.
- Repeated-load refcounts, joined worker/no-thread-call state, complete unload
  and loader-registration removal, then two reloads.

Initial unwind totals: catches=277/stubs=276/retry=138/controls=1. Each reload
adds 69 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=415 stubs=414 retry=138 controls=1
```

**All positive full-probe stderr is retained:** **416 x64 lines** (path + 415
dispatcher lines), **831 WoW64** (path + 830 transition/caller lines, 16-hex then
8-hex PC per exception). Raw and normalized line counts agree. Validate exact
names/order, counts, nonzero address widths and consistent caller. Only the
checked module path becomes `loaded module: <MODULE>` and absolute ASLR PC becomes `<PC>`;
caller module+offset/messages remain exact. CRLF-to-LF is the only other
normalization. Actual retained offsets: `kernelbase.dll+0004e7dc` (x64),
`kernelbase.dll+0004b499` (x86). Unexpected `safe_close()` or other diagnostic
lines are never filtered.

### Strict complete negative outputs

Mutations require exit 91 and **complete source-derived stdout prefixes and
stderr**, not matching substrings. Last-error remains raw and must be canonical
decimal u32. Corrupted payload requires exact original positive-control and
`Xegapi.dll.RegBuildNumberQuery` dispatcher identities (doubled on x86), then
the full payload assertion/failure. Adversarial helpers reject extra
stdout/stderr, late assertions, wrong paths/reasons, malformed last-error,
missing newline, wrong/missing/reordered dispatcher output and unknown controls.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| prefer-native cleared | 0 | 2 | 2 |
| altered entry | 73 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered payload | 1,036 | 5 | 7 |
| missing explicit native path | 0 | 1 | 1 |

Missing-native validator requires exit 91, no stdout and exactly
`regapi failure: ordinary LoadLibraryA (last-error=126)\n`. Its dedicated
adversarial test rejects wrong status, extra output/late assertion, wrong error
or failure reason and malformed error representations. No fallback is accepted.
An unmarked installed copy must match all 3,387 stdout and 416/831 stderr lines
under native-only loading; it is only a reference control.

Marked builtin mutations bind read-only over the **actual installed Wine DLL**
after kill **AND** wait, rather than trusting a marked target copy that may
redirect. Native mutations parse PE RVAs, never Wine code offsets. Probe import
audit allows only explicit OS/CRT dependencies; helpers reject regapi,
wtsapi32/winsta/advapi32/termsrv/ws2_32, unknown and duplicate DLLs. Actual probe
imports: kernel32 + eight explicit UCRT API sets; x86 additionally imports
msvcrt `_except_handler3`. No target/backend imports.

## All 24 real policy competitions per lane

Builtin bit set/clear × native candidate bit set/clear × six load orders:

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

Candidate bit is independently observed but does not control selection. The
native file is installed only in the private prefix's recognized system32
(x64) or syswow64 (x86), avoiding the app-local no-version heuristic. Default
removes WINEDLLOVERRIDES; explicit orders use `regapi=...`, disabled `regapi=`.
No WINEDLLPATH/global registry writes; fresh prefix applicable overrides are
audited. Canonical ancestors and unlink-before-create protect installed links.
Read-only overlay the actual installed builtin; kill **AND** wait every case,
including failures, before changing either competitor.

Winner proof combines mapped builtin marker/classification and FNV-1a64 of the
mapped 64-byte DOS header, not pathname alone. Separate 16-byte reserved-field
tags: `MPF-REGAPI-NAT01`/`MPF-REGAPI-BLT01`. Both reference/native matrices on
each architecture observed **10 native / 10 builtin / 4 disabled**, with fingerprints
`native=951d4e2a036a77ac`, `builtin=e47778f45dc4ef49`. Expected fingerprints are
computed from competitor bytes, not these recorded values. Both-set/default
selected native; builtin-clear/default selected builtin for either native bit.

## Safety and build details

Every Wine invocation, including version/init/kill/wait, uses unchanged shared
`mpf-vga-runtime/tests/data/sandbox.rs`: timeout/bwrap, private cleared
environment/network, read-only host except target, target-local HOME/cache/
temp/shm, masked run, minimal devices and null stdin. Cleanup always attempts
kill **and** wait, even after failures. Audit of the **earlier standalone
baselines** found **6 API + 26 policy kill/wait pairs per architecture**,
**64 pairs total**, not a paired-run total. A **4 GiB free-space guard** runs
before large prefix/build writes.

Pre-build archival checks canonical target/work/output ancestors and rejects
symlinks/nonregular output, escapes and every archive collision before rename.
RAII unit fixtures stay under real repo target and verify byte preservation,
ancestor aliases, work escapes and regular/nonregular/symlink collisions.

C uses strict Clang `-fms-extensions -std=c11 -O1` warnings and matching MinGW GCC
link `--fatal-warnings`. x64 uses GNU Windows directly. x86 preprocesses GNU
Windows headers, compiles as MSVC ABI, removes only optional `.sxdata` metadata,
and links a tiny msvcrt `_except_handler3` import library. No real SEH scope,
registration or unwind code is patched.

## Actual integrated evidence

Retained logs under `target/phase5-runner/`, inspected without rerunning Wine:

| Log | Observed result |
| --- | --- |
| [`regapi-live-x64-paired.log`](../../../target/phase5-runner/regapi-live-x64-paired.log) | **1 passed**, 0 failed, 23 filtered, 86.79 s; first attempt |
| [`regapi-live-x86-paired.log`](../../../target/phase5-runner/regapi-live-x86-paired.log) | **1 passed**, 0 failed, 23 filtered, 95.35 s; first attempt |
| [`regapi-host-integrated.log`](../../../target/phase5-runner/regapi-host-integrated.log) | **428 passed** = 3 runtime + 22 oracle helpers + 399 xtask unit (including 16 regapi builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`regapi-model-contract.log`](../../../target/phase5-runner/regapi-model-contract.log) | Portable `--lib`: **4 passed**, not native ABI/SEH proof |
| [`regapi-clippy-integrated.log`](../../../target/phase5-runner/regapi-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`regapi-review-native-pe.log`](../../../target/phase5-runner/regapi-review-native-pe.log) | Independent PE/source audit passed: all 69 ordinals/payloads/retries, exact imports/preference/checksum, 70 complete x64 unwind records and x86 PIC stubs untouched by base relocations |
| [`regapi-review-retained-baselines.log`](../../../target/phase5-runner/regapi-review-retained-baselines.log) | **23 passed**, 2 live ignored: 22 helpers plus offline replay of both earlier baselines' complete API/controls/matrices and cleanup |
| [`regapi-review-retained-consumption.log`](../../../target/phase5-runner/regapi-review-retained-consumption.log) | Independent source/artifact/mutation/overlay-consumption audit passed; all ten source pins, full probes, genuine policy cases and byte fingerprints checked; no Wine |

Paired artifacts under `target/regapi-runtime-live-oracle/`:

- [x64 `paired-5-1797522250638681089/`](../../../target/regapi-runtime-live-oracle/paired-5-1797522250638681089/)
- [x86 `paired-12-1797522253459654086/`](../../../target/regapi-runtime-live-oracle/paired-12-1797522253459654086/)

Each retains `paired-summary.txt`, successful `build-candidate.status`,
`fresh-candidate.dll`, source hashes, invocations/statuses, `builtin/`, `native/`,
`policy-reference/` and `policy-native/`. Both API lanes match twice against
source-derived stdout and complete normalized diagnostics (**3,387 stdout,
416/831 stderr lines per probe**). All strict controls above pass in both lanes,
and both 24-case matrices match expected results/diagnostics. The builtin lane
also retains the unchanged unmarked-reference control. Each fresh candidate
matches its current standalone output byte-for-byte. Raw streams and kill/wait
records remain available. Retained-evidence reviews are **offline audits, not
new live pairing**. These are **focused paired passes plus separate host/helper
validation**, not a full aggregate live-suite run. There were **no live failures,
confirmations or reruns**, and no diagnostic suppression.

### Earlier standalone evidence

Before integration, validation used bounded `target/phase5-runner/run.py` and
direct installed rustc/clippy-driver; no Cargo/native candidate build in that
oracle validation:

| Log under `target/phase5-runner/` | Result |
| --- | --- |
| `regapi-oracle-compile.log` | rustc `--test -D warnings`: pass |
| `regapi-oracle-helpers.log` | 22 passed, 2 ignored, 0 failed |
| `regapi-oracle-clippy.log` | strict `-D warnings`: pass |
| `regapi-oracle-fmt-check.log` | owned Rust files only: pass |
| `regapi-baseline-x64.log` | first run pass, 42.73 s |
| `regapi-baseline-x86.log` | first run pass, 45.03 s |
| `regapi-evidence-audit.log` | retained evidence/source pins/imports/cleanup audit: pass |

No rerun or diagnostic suppression. Artifacts below
`target/regapi-runtime-live-oracle/`:

- x64: `baseline-2-1797521692998541441/`
- x86: `baseline-2-1797521739988525086/`

Each retains source hashes, installed DLL, compiler/link/import audit,
independent expected trace, `builtin/` raw/normalized probes and controls,
`policy-reference/` all 24 expected/observed cases/fingerprints, invocations,
statuses and kill/wait logs. Installed reference sizes: **49,424 x64 bytes**
(DllCharacteristics `0x170`) and **45,337 x86** (`0x150`), bit 0x10 set on both.
Initialization/cleanup/compiler streams are retained separately from probe
comparison streams.

## Running and native integration

From `/home/neo/dev/mustum`, use the existing bounded runner. It supplies direct
installed `MPF_CARGO`, seeded offline Cargo state and target-only writable paths.
These are reproduction commands, not additional runs made for this documentation
update; use fresh labels to preserve logs. Host helpers require no Wine
(**22 passed, 2 live ignored**):

```sh
python3 -B target/phase5-runner/run.py 90 regapi-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-regapi-runtime --test live_runtime_oracle
```

Select only `native_regapi_matches_wine`: it already includes a complete
installed baseline, fresh build, native API lane and both 24-case matrices;
do not duplicate the standalone baseline just to pair. Opt-in is
`MPF_REGAPI_RUNTIME_LIVE=1`; target defaults to `x86_64-pc-windows-gnu`.
x86 requires `MPF_REGAPI_RUNTIME_TARGET=i686-pc-windows-gnu` and
`MPF_REGAPI_RUNTIME_BUILD_STD=1`; leave build-std unset for x64 (1 is rejected).

```sh
python3 -B target/phase5-runner/run.py 900 regapi-doc-paired-x64 \
  MPF_REGAPI_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-regapi-runtime --test live_runtime_oracle \
  native_regapi_matches_wine -- --ignored --exact --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 regapi-doc-paired-x86 \
  MPF_REGAPI_RUNTIME_LIVE=1 MPF_REGAPI_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_REGAPI_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-regapi-runtime --test live_runtime_oracle \
  native_regapi_matches_wine -- --ignored --exact --test-threads=1 --nocapture
```

The paired builder runs `cargo run --locked --offline -p xtask -- regapi-dll
--target TRIPLE`, adding `--build-std` for x86. Fresh regular unmarked outputs:
`target/regapi-runtime/regapi.dll` and `target/regapi-runtime/i686/regapi.dll`.
See [offline build and confinement](../PORTING.md#offline-build-and-confinement)
for installed Rust core/source/vendor, MinGW tools and sandbox prerequisites.
No downloads, unsandboxed Wine or writes outside target are permitted.

This proves the pinned source-defined stub/entry/loader contract, **not working
registry/terminal-services/security APIs**. Native Windows, legacy portable
live success, a full aggregate live suite and workspace-wide validation are
not claimed. **Phase 5 remains incomplete**.
