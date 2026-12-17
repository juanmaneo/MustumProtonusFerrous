# Independent utildll.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness for Wine **11.22**, pinned
at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Adapted from the committed wmasf
oracle. Expectations come from the pinned spec, winecrt0 helpers and loader
sources, not runtime implementation/model imports or captured output.

**Status:** complete builtin/fresh-native pairing passed on both x64 and x86
on the first attempt: **1 passed per architecture**, each including full API
lanes, mutation controls and both 24-case policy matrices. Main deliberately
ran focused paired selection, **not a full aggregate live suite**; all **18 host
helpers** passed separately in integrated host validation. Portable `--lib`,
strict all-targets Clippy and earlier source/format checks passed. No utildll
validation failures, confirmation reruns or diagnostic suppression occurred.

## Pinned source contract

The Makefile sets `EXTRADLLFLAGS = -Wb,--prefer-native`. Both installed reference
and fresh candidate must have DllCharacteristics bit **0x10 at PE + 0x5e set**.
A negative control clears only that bit. The policy matrix intentionally toggles
both competitors' bits after checking the original source-positive images.

No module C/resources/TLS/module-specific logger. Exactly two module imports,
both kernel32: `DisableThreadLibraryCalls` and `RaiseException`. The default
winecrt0 BOOL entry calls the former only for exact reason 1, ignores its result
and the reserved pointer, and returns low BOOL 1. These are ordinary DLL checks,
not driver entry checks; no terminal-service/network/backend implementation is
expected.

The exact **36 unknown-signature raising CODE exports**, in literal spec/ordinal
order, are below. This particular cached spec happens to be alphabetically
ordered; the oracle does not sort it or infer ordinals from alphabetical order.
The ordinal-aware mutation regression uses a synthetic alphabetical PE name
table with deliberately nonalphabetical ordinal mapping, for PE32 and PE32+.
C retains the 64-bit export-presence mask and shifts for indices above 31.

| Ordinal | Name |
| --- | --- |
| 1 | AsyncDeviceEnumerate |
| 2 | CachedGetUserFromSid |
| 3 | CalculateDiffTime |
| 4 | CalculateElapsedTime |
| 5 | CompareElapsedTime |
| 6 | ConfigureModem |
| 7 | CtxGetAnyDCName |
| 8 | CurrentDateTimeString |
| 9 | DateTimeString |
| 10 | ElapsedTimeString |
| 11 | EnumerateMultiUserServers |
| 12 | FormDecoratedAsyncDeviceName |
| 13 | GetAssociatedPortName |
| 14 | GetSystemMessageA |
| 15 | GetSystemMessageW |
| 16 | GetUnknownString |
| 17 | GetUserFromSid |
| 18 | HaveAnonymousUsersChanged |
| 19 | InitializeAnonymousUserCompareList |
| 20 | InstallModem |
| 21 | IsPartOfDomain |
| 22 | NetBIOSDeviceEnumerate |
| 23 | NetworkDeviceEnumerate |
| 24 | ParseDecoratedAsyncDeviceName |
| 25 | QueryCurrentWinStation |
| 26 | RegGetNetworkDeviceName |
| 27 | RegGetNetworkServiceName |
| 28 | SetupAsyncCdConfig |
| 29 | StandardErrorMessage |
| 30 | StrAsyncConnectState |
| 31 | StrConnectState |
| 32 | StrProcessState |
| 33 | StrSdClass |
| 34 | StrSystemWaitReason |
| 35 | TestUserForAdmin |
| 36 | WinEnumerateDevices |

All ten cached source SHA-256 pins are checked before live testing:

```text
dlls/utildll/Makefile.in
0f0a46c76fe3e1f65ee7c5cb17fe143d6dd8ceaa598a8037545421e5e443455e
dlls/utildll/utildll.spec
678067e1f049829f08764bd13e5862410f9228649048fd026e8aa51016871b2a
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

Each lane runs **two identical full probes**, each initial load plus two reloads,
matching **3156 source-derived stdout lines**:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE: exact absolute module path,
  correct machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code
  entry and prefer-native set. No resource/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is asserted but not printed. Exactly 36 named ordinal
  executable exports, no forwarders/entry aliases; nine missing names and
  missing ordinals 0, 37 and 65535.
- Exactly resolved imports and real loader flags/entry checked before manual
  hooks. Real attach/thread-disable state, repeated-load refcounts, joined
  worker, unload/registration removal and reload are checked.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook requires attach-only dispatch, full-width
  argument, low BOOL 1 despite backend return, no pointer reads/writes,
  automatic frame/buffer guards and preserved SP. Nonattach preserves last
  error; attach preserves the hook backend's last error.
- **216 stub catches + one local positive control = 217 catches**, through
  genuine caller nested `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess
  success adapters. Require exception 80000100, flags 1, two persistent strings
  (`utildll.dll` and exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Retained strings
  are checked again after stack clobbering, before unload.
- All 36 stubs invoked six times by name/ordinal across the lifecycle, including
  **72 retry cases**. RaiseException IAT returns twice with identical argument
  array/string pointers, then genuinely raises on call 3. No invented stub
  signature or resuming noncontinuable exceptions. Hooks are restored.

Initial totals: catches=145/stubs=144/retry=72/controls=1. Each reload adds 36
catches/stubs. Final stdout row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=217 stubs=216 retry=72 controls=1
```

Positive full API probes retain every stderr line: **218 x64** (path + 217 dispatcher lines),
**435 x86** (path + 434). x86 retains both transition/caller messages. Validate
exact names/order/count, widths/nonzero PCs, caller and `kernelbase.dll+OFFSET`.
Only the checked module path becomes `loaded module: <MODULE>` and absolute
ASLR PCs become `<PC>`; offsets/messages/order remain exact. CRLF-to-LF is the
only other normalization. Unexpected `safe_close()` or other messages fail.

All four current mutation controls require exit 91 and fully validated output:
cleared preference bit, altered
entry, altered ordinal-one export, and corrupted exception-module payload.
Missing explicit native path requires empty stdout and exactly one ordinary
load-failure stderr line, proving no fallback. An unchanged unmarked installed
reference must reproduce the full API trace under native-only loading. Builtin
mutations bind controlled target files read-only over the **actual installed
Wine DLL**, after kill **and** wait; marked copies alone could redirect to
installed bytes. Fresh-native mutations use parsed RVAs, not Wine code offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xtildll.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`utildll failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/utildll/replay-fixed.log)
passed **30 negatives**: altered **12/12**, missing **3/3** (x64/x86);
**16 positives (8/8)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/utildll/helpers.log)
records **19 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## All 24 real preference-policy cases

Separate C `--policy ORDER` mode tests builtin bit set/clear × candidate bit
set/clear × six orders, **24 cases per lane/architecture**:

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

The candidate's bit does **not** gate selection. A helper independently asserts
both-bits-set/default selects native. All four default bit combinations run live.

The regular unmarked candidate is installed only in the actual private-prefix
`drive_c/windows/system32/utildll.dll` or `syswow64/utildll.dll`. C validates the
recognized Windows system directory and loads its absolute Windows path,
avoiding the app-local no-version heuristic. Default removes WINEDLLOVERRIDES
entirely. Explicit orders use `utildll=n`, `utildll=n,b`, `utildll=b`,
`utildll=b,n`; disabled uses `utildll=`. No WINEDLLPATH. Fresh-prefix registry
files are audited for applicable overrides; no host/global registry changes.

The marked competitor is a controlled target file read-only bound over the
actual installed builtin. Every case uses a fresh process and kill **and**
wait before files/overlays change. Prefix installation checks canonical
ancestors and unlinks old leaf symlinks/hardlinks before create-new; it never
truncates linked installed bytes.

Winner proof combines actual mapped builtin marker/classification and raw
FNV-1a64 of the mapped 64-byte DOS header, not pathname. Distinct 16-byte tags
`MPF-UTILDLL-NATV` / `MPF-UTILDLL-BLTN` occupy unused e_res2 bytes [40..56].
Marker at 64, e_lfanew, code/imports/exports remain untouched. Host expectations
independently hash controlled images; fingerprints are not masked. Baseline
uses an unmarked installed reference as stand-in; pairing uses fresh builder
output. Different images' raw hashes need not equal across policy lanes.
Loaded cases have one exact checked system-path stderr line; disabled cases
have empty stderr. Commands, registry audits, raw matrices and expectations
remain in artifacts.

## Confinement, compilation and archival

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines every Wine
command, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-local
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; failed kill never skips wait.
Compile/build use shared confinement too; only candidate builds allow nested
user namespaces. No external writes, host installation or background jobs.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` checks canonical root/target/work/output ancestors, rejecting
symlink/nonregular output, work escape and every archive collision **before
rename** to `pre-build-utildll.dll`. All RAII fixtures, including escape
sentinels and sockets, live beneath real repository target. Tests also cover
prefix link safety, policy, independent inventory/counts and strict diagnostics.
Probe import allowlisting permits only explicit OS/CRT DLLs, never utildll or
backend DLLs. Controls reject wtsapi32, winsta, netapi32, rasapi32, setupapi and
arbitrary unknown imports.

C compilation uses Clang `-fms-extensions -std=c11 -O1 -Wall -Wextra -Werror
-Wshadow -Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW GCC.
x64 compiles directly to GNU target. The inherited x86 workaround uses GNU
preprocessing then MSVC-target compilation, removes only optional `.sxdata`,
and imports `_except_handler3` from msvcrt via dlltool with a target-local
absolute `--temp-prefix`. No SEH registration/scope/unwind code is patched.
Reusable observation storage remains static and reset each phase, retaining
the svrapi x86 `_chkstk` fix. Actual nested SEH frames, guards and SP checks
remain automatic. No `_chkstk` failure occurred here. Build/probe/init/compile/
shutdown bounds are 600/60/100/30/20 seconds plus three-second kill grace.

## Running and native integration

The package and `utildll-dll` CLI are integrated. Run from `/home/neo/dev/mustum`
through the existing bounded offline runner, which keeps HOME/XDG/temp/cache/
build state under target. See [native build prerequisites and confinement](../PORTING.md#offline-build-and-confinement).
Use distinct labels to preserve existing evidence. The helper-only command is:

```sh
python3 -B target/phase5-runner/run.py 90 utildll-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-utildll-runtime --test live_runtime_oracle
```

This currently runs **19 helpers**, with two live tests ignored. Exactly
`MPF_UTILDLL_RUNTIME_LIVE=1` enables the ignored tests. Target defaults to
`x86_64-pc-windows-gnu`; the only alternative, selected by
`MPF_UTILDLL_RUNTIME_TARGET`, is `i686-pc-windows-gnu`. Both use private
win64/WoW64 prefixes. `builtin_baseline` runs a full installed API/policy lane
and needs no BUILD_STD.

Main ran **only the fresh-paired test per architecture**, since each includes
its own complete installed baseline. Helpers passed in host validation; no
additional baseline-only or aggregate include-ignored run was performed during
integration. Reproduce the focused paired selection with:

```sh
python3 -B target/phase5-runner/run.py 900 utildll-doc-paired-x64 \
  MPF_UTILDLL_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-utildll-runtime --test live_runtime_oracle \
  native_utildll_matches_wine -- --ignored --exact
python3 -B target/phase5-runner/run.py 900 utildll-doc-paired-x86 \
  MPF_UTILDLL_RUNTIME_LIVE=1 MPF_UTILDLL_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_UTILDLL_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-utildll-runtime --test live_runtime_oracle \
  native_utildll_matches_wine -- --ignored --exact
```

The test runs the complete builtin API/policy lane, safely archives output,
and invokes `cargo run --locked --offline -p xtask -- utildll-dll --target TRIPLE`.
The runner supplies direct installed `MPF_CARGO`. x86 BUILD_STD is mandatory
and adds `--build-std`; x64 rejects it. Fresh outputs must be regular unmarked
bit-set images at `target/utildll-runtime/utildll.dll` and
`target/utildll-runtime/i686/utildll.dll`. The complete native API/policy lane
then runs, comparing both repeated API traces to the independent source model
and builtin traces. Only full success writes `paired-summary.txt`.

## Integrated evidence

Logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`utildll-live-x64-paired.log`](../../../target/phase5-runner/utildll-live-x64-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 78.77 s |
| [`utildll-live-x86-paired.log`](../../../target/phase5-runner/utildll-live-x86-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 86.76 s |
| [`utildll-host-integrated.log`](../../../target/phase5-runner/utildll-host-integrated.log) | **356 passed**: 3 runtime + 18 oracle helpers + 331 xtask unit (including 16 utildll builder) + 4 CLI; two live ignored, one xtask test filtered |
| [`utildll-model-contract.log`](../../../target/phase5-runner/utildll-model-contract.log) | Portable `--lib` **1 passed**; not native proof |
| [`utildll-clippy-integrated.log`](../../../target/phase5-runner/utildll-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |

Paired artifacts under `target/utildll-runtime-live-oracle/`:

- x64: `paired-12-1797514179654340582/`
- x86: `paired-8-1797514179654358105/`

Each retains `paired-summary.txt`, build exit 0, fresh candidate, and full
`builtin/`, `native/`, `policy-reference/` and `policy-native/` evidence. Each
API lane has two exact 3156-line stdout traces and 218 x64 / 435 WoW64 raw and
normalized stderr lines per probe, including the checked path. Repeated and
builtin/native normalized traces match. Both lanes' four mutation controls
and missing-native control exited 91; the builtin lane's unmarked reference
exited 0 with exact API parity. Each policy matrix independently passed all
24 cases, including source-positive default/native selection. Both pairings
passed without failures, reruns, suppression or relaxed checks. The 19 filtered
tests are focused test selection, **not diagnostic filtering**. No full
aggregate live-suite pass is claimed.

## Actual baseline evidence

Logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| `utildll-source-hashes.log` | Exact new module hashes |
| `utildll-installed-x64-pe.log`, `utildll-installed-x86-pe.log` | Exact 36 exports, positive bit and two imports audited |
| `utildll-oracle-contract.log` | All ten hashes, both independent inventories, 64-bit mask and static observation storage verified |
| `utildll-oracle-compile.log` | Direct rustc `--test -D warnings` passed |
| `utildll-oracle-helpers.log` | 18 helpers passed, two live ignored |
| `utildll-oracle-clippy-direct.log` | Direct Clippy `--test -D warnings` passed |
| `utildll-oracle-format.log` | Owned Rust formatting passed |
| `utildll-baseline-x64.log` | Complete API/controls + 24 policy cases passed first run, 45.29 s |
| `utildll-baseline-x86.log` | Complete API/controls + 24 policy cases passed first run, 49.48 s |
| `utildll-oracle-evidence-audit.log` | Exact repeated traces, control statuses, policy matrices and cleanup attempts verified |

Artifacts under `target/utildll-runtime-live-oracle/`:

- x64: `baseline-2-1797513614624473493/`
- x86: `baseline-2-1797513615233770222/`

Each includes `builtin/`, `policy-reference/`, installed-reference bytes,
expected trace, compiler/import/source logs and raw process outputs. Both
repeated probes had 3156 stdout lines and 218 x64 / 435 x86 stderr lines.
All four mutation controls and missing native exited 91. Unmarked reference
exited 0 with full API parity. Retained caller offsets are
`kernelbase.dll+0004e7dc` (x64) / `kernelbase.dll+0004b499` (x86).

Both policy baselines observed native fingerprint `1c3127ffc91d624f` and builtin
`ab12fb8f8dfdc9f4`. These are observations, never hardcoded expectations. The
ordinary source-positive default row was:

```text
policy loaded=1 marker=0 classification=native prefer_native=1 fingerprint=1c3127ffc91d624f loader=1 unload=1 absent=1
```

Each architecture recorded six API kill/wait pairs, all status 0, plus 26
policy pairs: all waits 0, 25 kills 0 and one accepted final no-server kill 1.
No wait skipped, including unconditional final cleanup. Neither baseline
needed a confirmation rerun, and prior modules' failures are not attributed
to this task. Strict diagnostics remain unchanged and unexpected lines fail.

These earlier baselines remain retained alongside the successful integrated
pairings above. No Wine or build was run for this documentation update.
Working utility/backend APIs, native Windows, legacy portable live-oracle
success and workspace-wide validation are not claimed; **Phase 5 remains
incomplete.**
