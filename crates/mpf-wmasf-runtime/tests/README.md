# Independent wmasf.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness for Wine **11.22**, pinned
at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Adapted from the dhcpcsvc6 oracle;
no runtime implementation/model, implementation headers or module import
library supplies expectations. The model follows the pinned spec, winecrt0
helpers and loader sources, not captured output.

**Status:** complete fresh-native paired tests passed on x64 and x86, **one
selected test per architecture**, including both entire API lanes and both
24-case policy matrices. Main deliberately did **not** run a full aggregate
live suite. The initial x86 paired attempt failed strict stderr; its unchanged
confirmation passed without suppression. Earlier compile/inventory and
standalone baseline failures remain retained below. See the
[native runtime port](../PORTING.md) for implementation/build details.

## Exact source contract

The module has no C/resources/TLS/module-specific logger. Its Makefile sets
`EXTRADLLFLAGS = -Wb,--prefer-native`: the installed reference and fresh native
must have DllCharacteristics bit **0x10 at PE + 0x5e set**. A negative control
clears only that bit. Policy cases deliberately toggle both competitors' bits
independently after validating the source-positive images.

Exactly two module imports are allowed, both kernel32:
`DisableThreadLibraryCalls` and `RaiseException`. The default winecrt0 BOOL
entry calls the former only for reason 1, ignores its result and the reserved
pointer, and returns low BOOL 1. These are ordinary DLL checks, not driver
entry checks. No ASF/media backend behavior is expected.

All **35 named exports are unknown-signature raising CODE stubs**. Spec order
is **not alphabetical**; the installed x64 and x86 name/ordinal tables match:

| Ordinal | Name |
| --- | --- |
| 1 | ASFCreateLibrary |
| 2 | ASFGetHeaderObject |
| 3 | ASFGetRootObject |
| 4 | ASFGetStreamPropertiesObject |
| 5 | ASFFindHeaderObject |
| 6 | ASFFindRootObject |
| 7 | ASFFindStreamPropertiesObject |
| 8 | CreateAsfCellPoolAllocator |
| 9 | ASFCreateIndexMaker |
| 10 | ASFCreateIndexMakerFileSink |
| 11 | ASFAddPresDelta |
| 12 | ASFAddSendDelta |
| 13 | ASFGUIDFromCodecID |
| 14 | ASFGUIDToCodecID |
| 15 | ASFReadHeaderFromFile |
| 16 | ASFCalculatePresDelta |
| 17 | ASFCreateBitrateTracker |
| 18 | ASFWriteHeaderToFile |
| 19 | ASFCreateIOMonitor |
| 20 | ASFGetDataUnitInfo |
| 21 | ASFCreateMediaObjectIndexMaker |
| 22 | ASFCreateStreamSelector |
| 23 | ASFGetTimeBase |
| 24 | ASFPresDeltaTimeToTime |
| 25 | ASFPresDeltaToFull |
| 26 | ASFPresFullToDelta |
| 27 | ASFPresTimeToSendTime |
| 28 | ASFPresTimeToTime |
| 29 | ASFReadHeaderFromFileHandle |
| 30 | ASFSendTimeToPresTime |
| 31 | ASFSendTimeToTime |
| 32 | ASFSetDataUnitInfo |
| 33 | ASFTimeToPresDeltaTime |
| 34 | ASFTimeToPresTime |
| 35 | ASFTimeToSendTime |

C uses a **64-bit export-presence mask**, including shifts, for all 35 ordinal
indices. The altered-export control locates ordinal 1 through the PE name
ordinal table rather than assuming the first alphabetical name is ordinal 1.
A PE32/PE32+ synthetic regression tests that distinction and exact changed byte.

All ten cached source SHA-256 pins are verified before live testing:

```text
dlls/wmasf/Makefile.in
903c76f5a24b487c47fbc6c3a91538a23e67fd345ee6ab901620cf1ed85a3a62
dlls/wmasf/wmasf.spec
f309dd5c2eba21fd09b58000d9f6c8ac9f18662bcf1c850c3e3e341e5e1cbc6c
libs/winecrt0/dll_main.c
19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9
libs/winecrt0/stub.c
0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac
tools/winebuild/import.c
f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195
dlls/ntdll/loader.c
597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f
dlls/ntdll/unix/loadorder.c
6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d
dlls/ntdll/unix/loader.c
59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b
dlls/ntdll/unix/virtual.c
a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe
server/mapping.c
324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074
```

## Full API, entry and unwind contract

Each lane runs **two identical full probes**. Each probe performs initial
load plus two reloads and matches **3149 source-derived stdout lines**:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact absolute module path,
  correct machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code
  entry, prefer-native set. No resource/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is asserted but not printed. Exactly 35 named ordinal
  executable exports, no forwarders/entry aliases; nine missing-name checks
  and missing ordinals 0, 36 and 65535.
- Exactly resolved module imports and real loader flags/entry checked before
  manual hooks. Real attach/thread-disable state, repeated-load refcounts,
  joined worker, unload/removal and reload are checked.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook requires attach-only dispatch, full-width
  instance, low BOOL 1 despite backend result, no pointer reads/writes,
  automatic frame/buffer guards and SP preservation. Nonattach preserves last
  error; attach preserves the hook backend's last error.
- **210 stub catches + one local positive control = 211 catches**, through
  genuine nested caller `__try`/`__finally`/`__except`. No VEH/longjmp/ExitProcess
  success adapter. Require exception 80000100, flags 1, two persistent strings
  (`wmasf.dll` and exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Retained strings
  are rechecked after stack clobbering, before unload.
- All 35 exports invoked six times by name/ordinal across the lifecycle,
  including **70 retry cases**. RaiseException IAT returns twice with identical
  argument-array/string pointers, then genuinely raises on call 3. No invented
  signature or resuming noncontinuable exceptions. All hooks are restored.

Initial totals: catches=141/stubs=140/retry=70/controls=1. Each reload adds
35 catches/stubs. Final stdout row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=211 stubs=210 retry=70 controls=1
```

Positive full API probes retain every stderr line: **212 x64** (path + 211 dispatcher lines), **423
x86** (path + 422). x86 retains both transition/caller messages. Validate exact
names/order/count, widths/nonzero PCs, caller and `kernelbase.dll+OFFSET`.
Only the checked module path becomes `loaded module: <MODULE>` and absolute
ASLR PCs become `<PC>`; offsets/messages/order remain exact. CRLF-to-LF is the
only other normalization. Unexpected `safe_close()` or other messages fail.

Current negative controls require exit 91 and fully validated output for cleared
preference bit, altered entry,
altered ordinal-one export and corrupted exception-module payload. The missing
explicit native path requires empty stdout and exactly one ordinary-load
failure stderr line, proving no fallback. An unchanged unmarked installed
reference must reproduce the entire API trace under native-only loading.
Builtin mutations bind controlled target files read-only over the **actual
installed Wine DLL** after kill **and** wait; a marked copy alone could redirect
to installed bytes. Fresh-native mutations use parsed RVAs, not Wine code offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xmasf.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`wmasf failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/wmasf/replay-fixed.log)
passed **40 negatives**: altered **12/20**, missing **3/5** (x64/x86);
**22 positives (8/14)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/wmasf/helpers.log)
records **19 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## Full real preference-policy competition

Separate C `--policy ORDER` mode runs **24 cases per lane/architecture**:
builtin bit set/clear × candidate bit set/clear × six load orders.

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

The candidate's own bit does **not** gate selection. A helper independently
asserts the ordinary both-bits-set/default source case selects native. All
four default bit combinations run live.

The unmarked regular candidate is installed only in the actual private-prefix
`drive_c/windows/system32/wmasf.dll` or `syswow64/wmasf.dll`. C validates the
recognized Windows system directory and loads its absolute Windows path,
avoiding the app-local no-version heuristic. Default removes WINEDLLOVERRIDES
entirely; explicit orders are `wmasf=n`, `wmasf=n,b`, `wmasf=b`, `wmasf=b,n`;
disabled is `wmasf=`. No WINEDLLPATH. Fresh-prefix registry files are audited
for applicable overrides; no host/global registry is changed.

The marked competitor is a controlled target file read-only bound over the
actual installed builtin. Every case uses a fresh process and kill **and**
wait before changing files/overlays. Prefix installation checks canonical
ancestors and unlinks existing leaf symlinks/hardlinks before create-new;
it never truncates linked installed bytes.

Winner proof combines the actual mapped builtin marker/classification and raw
FNV-1a64 of the mapped 64-byte DOS header, not pathname. Distinct 16-byte tags
`MPF-WMASF-NATIVE` / `MPF-WMASF-BUILTN` occupy unused e_res2 bytes [40..56].
The marker at 64, e_lfanew, code/imports/exports are untouched. Expected raw
fingerprints are independently computed from controlled files, not masked.
Baseline uses an unmarked installed reference as native stand-in; pairing uses
fresh builder output. Each lane has independent expected hashes; different
images' fingerprints need not equal. Loaded cases have one exact checked
system-path stderr line; disabled cases have empty stderr. Commands, registry
audits, complete raw matrices and per-case expectations remain in artifacts.

## Confinement, compilation and safe archival

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines every Wine
command, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-local
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even after failure; failed kill never skips wait.
Compile/build also use shared confinement; only candidate builds allow nested
user namespaces. No external writes, host installation or background jobs.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` checks canonical root/target/work/output ancestors and rejects
symlink/nonregular outputs, work escapes and every archive collision **before
rename** to `pre-build-wmasf.dll`. All RAII fixtures, including escape sentinels
and sockets, live beneath real repository target. Tests also cover prefix link
safety, policy expectations, independent inventory/counts and strict diagnostics.
Probe import allowlisting permits only explicit OS/CRT DLLs, never wmasf or a
media backend; helper controls reject wmvcore, wmasfcore, mfplat, mfreadwrite,
quartz and arbitrary unknown imports.

C uses Clang `-fms-extensions -std=c11 -O1 -Wall -Wextra -Werror -Wshadow
-Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW GCC. x64
compiles directly to the GNU target. The inherited x86 workaround uses GNU
preprocessing then MSVC-target compilation, removes only optional `.sxdata`,
and imports `_except_handler3` from msvcrt via dlltool with a target-local
absolute `--temp-prefix`. No SEH registration/scope/unwind code is patched.
Reusable observation storage remains static and reset each phase, preserving
the svrapi x86 `_chkstk` fix. Actual nested SEH frames, automatic guards and SP
checks remain automatic. No `_chkstk` failure occurred in this wmasf work.
Build/probe/init/compile/shutdown bounds: 600/60/100/30/20 seconds, plus
three-second kill grace.

## Running and native integration

From `/home/neo/dev/mustum`, use the existing bounded offline runner. It keeps
HOME/XDG/temp/cache/build state beneath `target/`, uses direct installed tools
and seeded offline Cargo state, and disables network/automatic installation.
Current host-only helpers (19 expected, two live ignored):

```sh
python3 -B target/phase5-runner/run.py 120 wmasf-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-wmasf-runtime --test live_runtime_oracle
```

Only exactly `MPF_WMASF_RUNTIME_LIVE=1` enables the ignored tests. TARGET defaults
to `x86_64-pc-windows-gnu`; its only alternative is `i686-pc-windows-gnu`.
Both architectures use private win64/WoW64 prefixes. `builtin_baseline` runs
the complete installed API/policy lane without a candidate build or BUILD_STD.

**Main ran only the fresh-paired test per architecture**, which already includes
the full installed baseline. No separate integrated baseline or full aggregate
include-ignored suite was run; host helpers ran separately. Reproduce that
selection with new log labels, preserving all recorded evidence:

```sh
python3 -B target/phase5-runner/run.py 900 wmasf-doc-paired-x64 \
  MPF_WMASF_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-wmasf-runtime --test live_runtime_oracle \
  -- --ignored --exact native_wmasf_matches_wine --test-threads=1
python3 -B target/phase5-runner/run.py 900 wmasf-doc-paired-x86 \
  MPF_WMASF_RUNTIME_LIVE=1 MPF_WMASF_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_WMASF_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-wmasf-runtime --test live_runtime_oracle \
  -- --ignored --exact native_wmasf_matches_wine --test-threads=1
```

Each selected paired test runs both complete API lanes, controls and both policy
matrices. The recorded runs' 19 filtered tests are test-name selection, **not
diagnostic filtering**; those were not 20-test aggregate passes.

The test runs the complete builtin API/policy baseline, safely archives output,
and invokes `cargo run --locked --offline -p xtask -- wmasf-dll --target TRIPLE`.
The runner supplies direct installed `MPF_CARGO`. x86 BUILD_STD is mandatory
and adds `--build-std`; x64 rejects it. Fresh outputs must be regular unmarked
bit-set images at `target/wmasf-runtime/wmasf.dll` and
`target/wmasf-runtime/i686/wmasf.dll`. Then the entire native API/policy lane
runs, comparing both repeated full API traces against source-derived expectations
and builtin traces. Both passing paired runs retain `paired-summary.txt`.
See [offline builds](../PORTING.md#offline-build-and-confinement) for prerequisites:
x64 needs installed Windows GNU `core`; x86 build-std uses installed Rust
`library/core` and `library/vendor` offline, subprocess-only `RUSTC_BOOTSTRAP=1`
and `-Z build-std=core`, without downloads or installed-source/workspace-lockfile
edits.

## Actual evidence and retained failures

All logs below are under `target/phase5-runner/`:

### Integrated paired evidence

| Log | Observed result |
| --- | --- |
| [`wmasf-live-x64-paired.log`](../../../target/phase5-runner/wmasf-live-x64-paired.log) | **1 passed**, 0 failed/ignored, 19 test-name-filtered; complete paired test |
| [`wmasf-live-x86-paired.log`](../../../target/phase5-runner/wmasf-live-x86-paired.log) | **FAILED: 0 passed, 1 failed**, 19 filtered; reference policy rejected extra stderr before candidate build |
| [`wmasf-live-x86-paired-confirm.log`](../../../target/phase5-runner/wmasf-live-x86-paired-confirm.log) | Unchanged complete paired test **1 passed**, 0 failed/ignored, 19 filtered |
| [`wmasf-host-integrated.log`](../../../target/phase5-runner/wmasf-host-integrated.log) | **339 passed**: 3 runtime unit + 18 oracle helpers + 314 xtask unit + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`wmasf-model-contract.log`](../../../target/phase5-runner/wmasf-model-contract.log) | Portable library **2 passed**, not native proof |
| [`wmasf-clippy-integrated.log`](../../../target/phase5-runner/wmasf-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |

The 314 xtask passes include **15 wmasf builder tests**. These results do not
claim a full aggregate live-suite run.

Verified artifacts beneath `target/wmasf-runtime-live-oracle/`:

| Run | Directory |
| --- | --- |
| Passing x64 pairing | `paired-12-1797513035860264689/` |
| Passing unchanged x86 pairing | `paired-5-1797513135633800269/` |
| Failed initial x86 pairing | `paired-8-1797513035860737472/` |

Both passing pairs retain successful build status, fresh candidate bytes and
`paired-summary.txt`. Each `builtin/` and `native/` lane has two exact
**3149-line stdout traces**, plus **212 x64 / 423 WoW64 raw and normalized
stderr lines per probe**. Repeated and builtin/native normalized traces match.
All five rejection controls (cleared preference bit, entry, export, payload and
missing native) exit 91 in each lane; the builtin lane's unchanged unmarked
reference exits 0. `policy-reference/` and `policy-native/` each match all 24
independently expected rows.

The initial paired x86 attempt failed strict stderr in
`paired-8-1797513035860737472/policy-reference/case-b0-n1-b_n`. Exact expected
stdout was retained, with process exit 0:

```text
policy loaded=1 marker=1 classification=builtin prefer_native=0 fingerprint=b97ce809c13448cc loader=1 unload=1 absent=1
```

Raw stderr contains the verified path and the unexpected second line:

```text
C:\windows\syswow64\wmasf.dll
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

This was **before candidate build/native lane** (`build-candidate.status` absent);
`cleanup=None` reports no cleanup error. The failed test remains failed and all
raw artifacts/logs are retained. The unchanged confirmation passed both full
lanes, controls and both matrices without source/binary changes, automatic
retry, stderr suppression or relaxed assertions.

### Earlier compile and standalone baseline history

| Log | Observed result |
| --- | --- |
| `wmasf-source-hashes.log` | Exact new module hashes |
| `wmasf-installed-x64-pe.log`, `wmasf-installed-x86-pe.log` | 35 nonalphabetical ordinal exports, positive bit and two imports audited |
| `wmasf-oracle-compile.log`, `wmasf-oracle-contract.log` | Initial failure: 34 entries instead of 35; missing ordinal 28 identified before any Wine run |
| `wmasf-oracle-compile-fixed.log`, `wmasf-oracle-contract-fixed.log` | Corrected compile passed; all ten hashes and both independent inventories match pinned spec |
| `wmasf-oracle-helpers.log` | 18 helpers passed, two live ignored |
| `wmasf-oracle-clippy-direct.log` | Direct Clippy `--test -D warnings` passed |
| `wmasf-oracle-format.log` | Owned Rust formatting passed |
| `wmasf-baseline-x64.log` | Complete API/controls + 24 policy cases passed, 33.75 s |
| `wmasf-baseline-x86.log` | API/controls passed; policy case 3 rejected extra stderr, 19.95 s |
| `wmasf-baseline-x86-confirm.log` | Unchanged complete API/controls + 24 policy rerun passed, 33.67 s |
| `wmasf-oracle-evidence-audit.log` | Exact repeated trace counts, control statuses, policy matrices and cleanup attempts checked across all three runs |

Artifact roots under `target/wmasf-runtime-live-oracle/`:

- Passing x64: `baseline-2-1797512548684777861/`
- Failed first x86: `baseline-2-1797512548196911065/`
- Passing unchanged x86: `baseline-2-1797512597422967191/`

Every run retained two 3149-line API stdout traces; stderr had 212 x64 / 423 x86
lines. All four API mutations and missing-native controls exited 91;
unmarked reference exited 0 with full parity. Retained caller offsets are
`kernelbase.dll+0004e7dc` (x64) and `kernelbase.dll+0004b499` (x86).

All observed baseline policy fingerprints were native `6c98b8695b3c436d` and
builtin `b97ce809c13448cc`; these are observations, not hardcoded expectations.
The ordinary source-positive default row was:

```text
policy loaded=1 marker=0 classification=native prefer_native=1 fingerprint=6c98b8695b3c436d loader=1 unload=1 absent=1
```

The initial standalone x86 baseline failure was `case-b1-n1-n_b.stderr`:
expected the system-path line only, but the raw stream contained:

```text
C:\windows\syswow64\wmasf.dll
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

It remains a failed test, not a filtered or reclassified pass. No source or
binary changed before the single confirmation rerun; no automatic retry or
stderr suppression was added. That standalone x64 baseline was not rerun.
Both complete passing baselines have all 24 policy rows. Each recorded six API kill/wait pairs, all status 0,
and 26 policy pairs: all waits 0, 25 kills 0 and one accepted final no-server
kill 1. The failed run also recorded every cleanup: six API pairs (all 0),
five policy pairs (all waits 0, four kills 0 and final kill 1). No wait skipped.

Only documentation was changed for this update; no Wine/build/commit was run.
Native Windows, working ASF/media APIs, legacy portable live-oracle success and
workspace-wide validation are not claimed. The portable library's two tests
are separate model evidence; **Phase 5 remains incomplete**.
