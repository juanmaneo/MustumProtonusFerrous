# Independent feclient.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness for Wine **11.22**, pinned
at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Adapted from the utildll oracle.
Expectations follow pinned spec, winecrt0 helpers and loader sources, never
runtime implementation/model imports or captured output.

**Status:** complete builtin/fresh-native pairing passed on x64 first attempt
and x86 in an unchanged focused confirmation. The initial x86 pairing remains
**failed** for extra `safe_close()` stderr in the native policy matrix; raw
evidence is retained below. Both passing runs cover full API lanes, controls
and both 24-case matrices. Main ran focused paired selection, **not a full
aggregate live suite**; all **18 helpers** passed in integrated host validation.
Earlier standalone baselines passed first attempt on both architectures.
Portable `--lib` and strict all-targets Clippy also passed.

## Critical source difference: prefer-native clear

`dlls/feclient/Makefile.in` contains only `MODULE    = feclient.dll`, with no
`--prefer-native`. Both installed reference and fresh candidate must have
DllCharacteristics bit **0x10 at PE + 0x5e clear**. The negative preference
mutation **sets** only that bit and must be rejected. The independent positive
trace says `prefer_native=0`. The source-default real policy case (both original
bits clear) must select **builtin**, unlike utildll.

No module C/resources/TLS/module-specific logger. Exactly two module imports,
both kernel32: `DisableThreadLibraryCalls` and `RaiseException`. Default
winecrt0 BOOL entry calls the former only for exact reason 1, ignores its
result/reserved pointer and returns low BOOL 1. These are ordinary DLL checks,
not driver entry checks. No EFS/encryption/backend implementation is expected.

## Exact 50-export inventory and source pins

All exports are named, unknown-signature raising **CODE stubs**. Literal spec
ordinal order is **not alphabetical** and must not be sorted:

| Ordinal | Name |
| --- | --- |
| 1 | EfsUtilGetCurrentKey |
| 2 | EdpAllowFileAccessForProcess |
| 3 | EdpConsumerCredentialCreate |
| 4 | EdpConsumerCredentialQuery |
| 5 | EdpContainerizeFile |
| 6 | EdpCredentialCreate |
| 7 | EdpCredentialDelete |
| 8 | EdpCredentialExists |
| 9 | EdpCredentialQuery |
| 10 | EdpDecontainerizeFile |
| 11 | EdpDplPolicyEnabledForUser |
| 12 | EdpDplStartCredServiceIfDplEnabledForUser |
| 13 | EdpDplUpgradePinInfo |
| 14 | EdpDplUpgradeVerifyUser |
| 15 | EdpDplUserCredentialsSet |
| 16 | EdpDplUserUnlockComplete |
| 17 | EdpDplUserUnlockStart |
| 18 | EdpFree |
| 19 | EdpGetContainerIdentity |
| 20 | EdpGetCredServiceState |
| 21 | EdpIsConsumerDataProtectionEnforced |
| 22 | EdpIsConsumerDataProtectionSupported |
| 23 | EdpPurgeAppLearningEvents |
| 24 | EdpQueryCredServiceInfo |
| 25 | EdpQueryDplEnforcedPolicyOwnerIds |
| 26 | EdpQueryRevokedPolicyOwnerIds |
| 27 | EdpRmsClearKeys |
| 28 | EdpSetCredServiceInfo |
| 29 | EdpUnprotectFile |
| 30 | EdpWriteLogSiteLearningEvents |
| 31 | EfsClientCloseFileRaw |
| 32 | EfsClientCopyFileRaw |
| 33 | EfsClientDecryptFile |
| 34 | EfsClientDuplicateEncryptionInfo |
| 35 | EfsClientEncryptFileEx |
| 36 | EfsClientFileEncryptionStatus |
| 37 | EfsClientFreeKeyInfo |
| 38 | EfsClientFreeProtectorList |
| 39 | EfsClientGetEncryptedFileVersion |
| 40 | EfsClientGetKeyInfo |
| 41 | EfsClientOpenFileRaw |
| 42 | EfsClientQueryProtectors |
| 43 | EfsClientReadFileRaw |
| 44 | EfsClientWriteFileRaw |
| 45 | EfsClientWriteFileWithHeaderRaw |
| 46 | EfsReprotectFile |
| 47 | FeClientInitialize |
| 48 | GetLockSessionUnwrappedKey |
| 49 | GetLockSessionWrappedKey |
| 50 | OefsCheckSupport |

C retains 64-bit export-presence masks/shifts for all 50 indices. The PE32 and
PE32+ mutation fixtures use all 50 actual names, with computed non-overlapping
name-pointer/ordinal/string regions and image/section bounds. Ordinal 1 is
alphabetical name-table index **45**, not zero. The regression checks the exact
single changed byte and rejection of missing ordinal 1 or already-altered name.

All ten cached source SHA-256 pins are checked before live testing:

```text
dlls/feclient/Makefile.in
de94c6600e10e0d9358f985a530f1914244e31d585f8fae005edb8820ab9164f
dlls/feclient/feclient.spec
67f69863ac288a1f5efa3113d8b4142bb21be9955f71141d777227ef922c5603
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

Each lane runs **two identical full probes**, each with initial load plus two
reloads, matching **3254 source-derived stdout lines**:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE: exact absolute path, correct
  machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code entry and
  prefer-native clear. No resource/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is asserted but not printed. Exactly 50 named ordinal
  executable exports, no forwarders/entry aliases; nine missing names and
  missing ordinals 0, 51 and 65535.
- Exactly resolved imports and real loader flags/entry checked before manual
  hooks. Real attach/thread-disable state, repeated-load refcounts, joined
  worker, unload/registration removal and reload checked.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook requires attach-only dispatch, exact
  full-width argument, low BOOL 1 despite backend return, no pointer reads or
  writes, automatic frame/buffer guards and preserved SP. Nonattach preserves
  last error; attach preserves the hook backend's last error.
- **300 stub catches + one local positive control = 301 catches**, using
  genuine caller nested `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess
  success adapters. Require exception 80000100, flags 1, two persistent strings
  (`feclient.dll` and exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Strings are checked
  again after stack clobbering, before unload.
- All 50 stubs invoked six times by name/ordinal across the lifecycle, including
  **100 retries**. RaiseException IAT returns twice with identical argument-array
  and string pointers, then genuinely raises on call 3. No invented signature
  or resuming noncontinuable exceptions. Hooks restored.

Initial totals: catches=201/stubs=200/retry=100/controls=1. Each reload adds 50
catches/stubs. Final stdout row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=301 stubs=300 retry=100 controls=1
```

Positive full API probes retain every stderr line: **302 x64** (path + 301 dispatcher lines),
**603 x86** (path + 602). x86 retains both transition/caller messages. Validate
names/order/count, widths/nonzero PCs, caller and `kernelbase.dll+OFFSET`.
Only the checked path becomes `loaded module: <MODULE>` and absolute ASLR PCs
become `<PC>`; offsets/messages/order remain exact. CRLF-to-LF is the only other
normalization. Unexpected `safe_close()` or other diagnostics fail the test.

Current negative controls require exit 91 and fully validated output for set
preference bit, altered entry,
altered ordinal-one export and corrupted exception-module payload. Missing
explicit native path requires empty stdout and exactly one ordinary-load
failure stderr line, proving no fallback. An unchanged unmarked installed
reference must reproduce full API parity under native-only loading. Builtin
mutations bind controlled target files read-only over the **actual installed
Wine DLL**, after kill **and** wait; a marked copy alone could redirect to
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
`Xeclient.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`feclient failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/feclient/replay-fixed.log)
passed **40 negatives**: altered **12/20**, missing **3/5** (x64/x86);
**21 positives (8/13)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/feclient/helpers.log)
records **19 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## All 24 real policy competition cases

Separate C `--policy ORDER` mode tests builtin bit set/clear × candidate bit
set/clear × six orders, **24 cases per lane/architecture**:

| Order | Builtin bit set (mutation) | Builtin bit clear (source) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

The candidate's bit does **not** gate selection. A dedicated helper asserts
both-original-bits-clear/default selects builtin. All four default combinations
run live; neither competitor's positive source-bit check is weakened.

The regular unmarked candidate is installed only in the actual private-prefix
`drive_c/windows/system32/feclient.dll` or `syswow64/feclient.dll`. C validates
the recognized Windows system directory and loads that absolute Windows path,
avoiding the app-local no-version heuristic. Default removes WINEDLLOVERRIDES
entirely; explicit values are `feclient=n`, `feclient=n,b`, `feclient=b`,
`feclient=b,n`; disabled is `feclient=`. No WINEDLLPATH. Fresh-prefix registry
files are audited for applicable overrides; no host/global registry changes.

The marked competitor is a target-local controlled file read-only bound over
the actual installed builtin. Every case uses a fresh process, followed by
kill **and** wait before changing files/overlays. Prefix installation checks
canonical ancestors and unlinks old leaf symlinks/hardlinks before create-new;
it never truncates linked installed bytes.

Winner proof combines actual mapped builtin marker/classification and raw
FNV-1a64 of the mapped 64-byte DOS header, not pathname. Distinct 16-byte tags
`MPF-FECLIENT-NAT` / `MPF-FECLIENT-BLT` occupy unused e_res2 bytes [40..56].
Marker at 64, e_lfanew, code/imports/exports stay untouched. Expected raw hashes
are independently computed from controlled images, never masked. Baseline
uses an unmarked installed reference as stand-in; pairing uses fresh builder
output. Different images' raw hashes need not equal across policy lanes.
Loaded cases have one exact checked system-path stderr line; disabled cases
have empty stderr. Raw matrices, expectations, registry audits and commands
remain in artifacts.

## Confinement, compilation and archival

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines every Wine
command, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-local
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; a failed kill never skips wait.
Compile/build use shared confinement too; only candidate builds allow nested
user namespaces. No external writes, host installation or background jobs.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` checks canonical root/target/work/output ancestors and rejects
symlink/nonregular output, work escape and every archive collision **before
rename** to `pre-build-feclient.dll`. All RAII fixtures, including escape
sentinels and sockets, live beneath real repository target. Helpers also cover
prefix link safety, independent inventory/counts, policy and strict diagnostics.
Probe import allowlisting permits only explicit OS/CRT DLLs, never feclient or
backend DLLs. Controls reject efsadu, efssvc, bcrypt, crypt32, ncrypt and any
unknown DLL; no implementation source/import library is linked.

C uses Clang `-fms-extensions -std=c11 -O1 -Wall -Wextra -Werror -Wshadow
-Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW GCC. x64
compiles directly to GNU target. The inherited x86 workaround uses GNU
preprocessing then MSVC-target compilation, removes only optional `.sxdata`,
and imports `_except_handler3` from msvcrt via dlltool with a target-local
absolute `--temp-prefix`. No SEH registration/scope/unwind code is patched.
Reusable observation storage is static and reset each phase, retaining the
svrapi x86 `_chkstk` fix. Real nested SEH frames, guards and SP checks remain
automatic. No `_chkstk` failure occurred here. Build/probe/init/compile/shutdown
bounds are 600/60/100/30/20 seconds plus three-second kill grace.

## Running and native integration

The package and `feclient-dll` CLI are integrated. From `/home/neo/dev/mustum`,
use the existing bounded offline runner, keeping HOME/XDG/temp/cache/build
state under target. See [native build prerequisites and confinement](../PORTING.md#offline-build-and-confinement).
Use distinct labels to preserve existing logs. The helper-only command is:

```sh
python3 -B target/phase5-runner/run.py 90 feclient-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-feclient-runtime --test live_runtime_oracle
```

This currently runs **19 helpers**, with two live tests ignored. Exactly
`MPF_FECLIENT_RUNTIME_LIVE=1` enables the ignored tests. Target defaults to
`x86_64-pc-windows-gnu`; the only alternative, selected by
`MPF_FECLIENT_RUNTIME_TARGET`, is `i686-pc-windows-gnu`. Both use private
win64/WoW64 prefixes. `builtin_baseline` runs the full installed API/policy lane
without BUILD_STD or a candidate build.

Main ran **focused fresh-paired selection**, since each pairing includes its
own complete installed baseline. Helpers passed in host validation; no extra
baseline-only or aggregate include-ignored run was performed during integration.
The initial x86 pairing failed; its single unchanged focused confirmation
passed. Reproduce the focused selection with:

```sh
python3 -B target/phase5-runner/run.py 900 feclient-doc-paired-x64 \
  MPF_FECLIENT_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-feclient-runtime --test live_runtime_oracle \
  native_feclient_matches_wine -- --ignored --exact
python3 -B target/phase5-runner/run.py 900 feclient-doc-paired-x86 \
  MPF_FECLIENT_RUNTIME_LIVE=1 MPF_FECLIENT_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_FECLIENT_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-feclient-runtime --test live_runtime_oracle \
  native_feclient_matches_wine -- --ignored --exact
```

The test runs the full builtin API/policy lane, safely archives old output,
then invokes `cargo run --locked --offline -p xtask -- feclient-dll --target TRIPLE`.
The runner supplies direct installed `MPF_CARGO`. x86 BUILD_STD is mandatory
and adds `--build-std`; x64 rejects it. Fresh outputs must be regular unmarked
**bit-clear** images at `target/feclient-runtime/feclient.dll` and
`target/feclient-runtime/i686/feclient.dll`. The entire native API/policy lane
then runs, comparing both repeated API traces against the independent source
model and builtin traces. Only full success writes `paired-summary.txt`.

## Integrated evidence

Logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`feclient-live-x64-paired.log`](../../../target/phase5-runner/feclient-live-x64-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 61.93 s |
| [`feclient-live-x86-paired.log`](../../../target/phase5-runner/feclient-live-x86-paired.log) | **FAILED: 0 passed, 1 failed**, 19 filtered, 51.06 s; native policy rejected extra stderr |
| [`feclient-live-x86-paired-confirm.log`](../../../target/phase5-runner/feclient-live-x86-paired-confirm.log) | Unchanged complete pairing **1 passed**, 0 failed/ignored, 19 filtered, 71.25 s |
| [`feclient-host-integrated.log`](../../../target/phase5-runner/feclient-host-integrated.log) | **373 passed**: 3 runtime + 18 oracle helpers + 348 xtask unit (including 16 feclient builder) + 4 CLI; two live ignored, one xtask test filtered |
| [`feclient-model-contract.log`](../../../target/phase5-runner/feclient-model-contract.log) | Portable `--lib` **6 passed**; not native proof |
| [`feclient-clippy-integrated.log`](../../../target/phase5-runner/feclient-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |
| [`phase5-seven-runtime-host-regression.log`](../../../target/phase5-runner/phase5-seven-runtime-host-regression.log) | Seven runtimes + xtask host regression **491 passed**: 21 runtime + 118 helpers + 348 xtask unit + 4 CLI; 14 live ignored, one xtask test filtered |

Artifacts under `target/feclient-runtime-live-oracle/`:

- Passing x64: `paired-5-1797515207283574976/`
- Passing unchanged x86 confirmation: `paired-5-1797515281855935158/`
- Failed initial x86 pairing: `paired-5-1797515207703322027/`

Each passing run retains `paired-summary.txt`, build exit 0, fresh candidate,
and full `builtin/`, `native/`, `policy-reference/` and `policy-native/` evidence.
Each API lane has two exact **3254-line stdout traces**, **302 x64 / 603 WoW64
raw and normalized stderr lines per probe**, and the entry/SEH/retry totals
specified above. Repeated and builtin/native normalized traces match. Both
lanes' four mutation controls and missing-native control exited 91; the builtin
lane's unchanged unmarked reference exited 0 with full API parity. Both policy
matrices independently matched all 24 rows, including both-clear/default
builtin selection. Diagnostics remain strict, with only the verified path and
absolute ASLR PCs normalized (plus CRLF to LF). The 19 filtered tests are
focused selection, not diagnostic filtering. **No full aggregate live-suite
pass is claimed.**

### Retained x86 pairing failure

`feclient-live-x86-paired.log` remains **failed**, with no `paired-summary.txt`.
Its build, both API lanes and reference policy matrix passed. The native
matrix stopped in `policy-native/case-b1-n1-n_b`, whose exact expected stdout
was retained and whose probe exited **0**:

```text
policy loaded=1 marker=0 classification=native prefer_native=1 fingerprint=6a76a9261459bbaf loader=1 unload=1 absent=1
```

Raw stderr retained the checked path and one unexpected assertion:

```text
C:\windows\syswow64\feclient.dll
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

Cleanup had no error (`cleanup=None`). The unchanged focused confirmation
passed both complete API lanes, controls and both matrices; its fresh candidate
is byte-identical to the failed run's. No automatic retry, diagnostic
suppression or relaxed assertions were used; both raw attempts remain retained.

## Actual baseline evidence

Logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| `feclient-source-hashes.log` | Exact new module source hashes |
| `feclient-installed-x64-pe.log`, `feclient-installed-x86-pe.log` | Exact 50 ordinal exports, clear bit and two imports audited |
| `feclient-oracle-contract.log` | Ten hashes, independent literal inventories, 64-bit mask, clear-bit contract and static observation storage verified |
| `feclient-oracle-compile.log` | Direct rustc `--test -D warnings` passed |
| `feclient-oracle-helpers.log` | 18 helpers passed, two live ignored |
| `feclient-oracle-clippy-direct.log` | Direct Clippy `--test -D warnings` passed |
| `feclient-oracle-format.log` | Owned Rust formatting passed |
| `feclient-baseline-x64.log` | Full API/controls + 24 policy cases passed first run, 41.86 s |
| `feclient-baseline-x86.log` | Full API/controls + 24 policy cases passed first run, 44.20 s |
| `feclient-oracle-evidence-audit.log` | Repeated traces, control statuses, bit-clear/default builtin winner, policy matrices and cleanup attempts verified |

Artifact roots under `target/feclient-runtime-live-oracle/`:

- x64: `baseline-2-1797514714072567289/`
- x86: `baseline-2-1797514714689243957/`

Both include `builtin/`, `policy-reference/`, installed-reference bytes,
expected trace, compiler/import/source logs and raw process outputs. Each of
the two repeated probes had 3254 stdout lines and 302 x64 / 603 x86 stderr
lines. All four mutation controls and missing native exited 91; unmarked
reference exited 0 with full API parity. The set-bit control was rejected with
`unexpected prefer-native DllCharacteristics bit`. Caller offsets remain
`kernelbase.dll+0004e7dc` (x64) and `kernelbase.dll+0004b499` (x86).

Both policy baselines observed native fingerprint `6a76a9261459bbaf` and builtin
`1b381ad81dfc4fee`. These are evidence, never hardcoded expectations. The
ordinary source-bit-clear `case-b0-n0-default.stdout` row was:

```text
policy loaded=1 marker=1 classification=builtin prefer_native=0 fingerprint=1b381ad81dfc4fee loader=1 unload=1 absent=1
```

Each architecture recorded six API kill/wait pairs, all status 0, plus 26 policy
pairs: all waits 0, 25 kills 0 and one accepted final no-server kill 1. No wait
skipped. These standalone baselines had no failures or confirmation reruns;
the later x86 pairing failure is separately retained above. Strict diagnostics
remain unchanged.

No Wine or build was run for this documentation update. The separate legacy
portable live test still requires its `target/oracle` fixtures and was not run
here. Working EFS/encryption/backend APIs, native Windows, workspace-wide
validation and global coverage are not claimed; **Phase 5 remains incomplete.**
