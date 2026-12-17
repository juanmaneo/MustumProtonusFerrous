# Independent svrapi.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Adapted from committed msdelta tests (`fad7d8d`). Expectations come from pinned
sources, not recorded baseline stdout or runtime/builder imports. See the
[native runtime port](../PORTING.md) for the implementation/build contract.

## Critical difference: no prefer-native flag

The exact Makefile is just `MODULE    = svrapi.dll` plus newline. There is **no
--prefer-native**. Both installed images, the fresh candidate, and full positive
C probes must have **DllCharacteristics bit 0x10 at PE + 0x5e clear**. Positive
API stdout says **`prefer_native=0`**, never the inherited msdelta value 1.

A dedicated altered-prefer control sets only that bit and requires the full
API probe to reject it. Host tests independently check that the mutation changes
only bit 0x10 and that the source-derived trace requires zero. The separate
loader-policy matrix deliberately toggles both competitors' bits through all
four combinations; this does not relax the positive image contract. The ordinary
source case (both bits clear, default order) must select **builtin**.

## Exact inventory and pinned hashes

These 20 exports are unknown-signature raising **code** stubs, not working
server/network APIs or forwarded functions. The spec and both installed PE
tables agree on these names and ordinals:

| Ordinal | Name |
| --- | --- |
| 1 | `NetAccessAdd` |
| 2 | `NetAccessCheck` |
| 3 | `NetAccessDel` |
| 4 | `NetAccessEnum` |
| 5 | `NetAccessGetInfo` |
| 6 | `NetAccessGetUserPerms` |
| 7 | `NetAccessSetInfo` |
| 8 | `NetConnectionEnum` |
| 9 | `NetFileClose` |
| 10 | `NetFileEnum` |
| 11 | `NetSecurityGetInfo` |
| 12 | `NetServerGetInfo` |
| 13 | `NetSessionDel` |
| 14 | `NetSessionEnum` |
| 15 | `NetSessionGetInfo` |
| 16 | `NetShareAdd` |
| 17 | `NetShareDel` |
| 18 | `NetShareEnum` |
| 19 | `NetShareGetInfo` |
| 20 | `NetShareSetInfo` |

No module C/logger, resources or TLS are expected. Actual resolved module
imports must be exactly `kernel32.dll!DisableThreadLibraryCalls` and
`RaiseException`. Default winecrt0 DllMain calls the former only for exact
process attach (reason 1), ignores its return and reserved pointer, and returns
low BOOL 1. Fresh native candidates must have no Wine builtin marker.

Setup checks all ten SHA256s below `target/wine`, plus exact Makefile/spec text.
All checks passed in the final baselines and passing paired runs on both architectures:

| Pinned source | SHA256 |
| --- | --- |
| `dlls/svrapi/Makefile.in` | `67d890f5d57582039a4f75384d46cf73ce3ca90d625a62499b969c2fa13f8e08` |
| `dlls/svrapi/svrapi.spec` | `23d03e75daa886f0d4aef04a60be2b31824b473ed8ff67a36abe328b8ffce914` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

No implementation headers, source or import library are compiled into the probe.

## Running the integrated oracle

Run from `/home/neo/dev/mustum` using the existing bounded offline runner. It
keeps HOME/XDG/temp/build artifacts under `target/`, uses direct installed tools
and seeded Cargo state, and disables network/automatic toolchain installation.
Current host-only helpers (18 expected, two live tests ignored):

```sh
python3 -B target/phase5-runner/run.py 120 svrapi-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-svrapi-runtime --test live_runtime_oracle
```

Current full suites contain 18 helpers plus baseline and pairing (20 tests expected):

```sh
python3 -B target/phase5-runner/run.py 900 svrapi-doc-live-x64 \
  MPF_SVRAPI_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-svrapi-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 svrapi-doc-live-x86 \
  MPF_SVRAPI_RUNTIME_LIVE=1 MPF_SVRAPI_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_SVRAPI_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-svrapi-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture
```

The recorded x86 aggregate passed 19/19; the recorded x64 aggregate **failed
18 passed/1 failed**, followed by a passing unchanged focused paired confirmation
([evidence](#observed-integrated-evidence)). To run that complete paired test only:

```sh
python3 -B target/phase5-runner/run.py 900 svrapi-doc-paired-confirm-x64 \
  MPF_SVRAPI_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-svrapi-runtime --test live_runtime_oracle \
  -- --ignored --exact native_svrapi_matches_wine --test-threads=1 --nocapture
```

Exactly `MPF_SVRAPI_RUNTIME_LIVE=1` enables the ignored tests. TARGET defaults
to `x86_64-pc-windows-gnu`; the only alternative is `i686-pc-windows-gnu`. Both
use private win64/WoW64 prefixes. Baseline-only replaces the final harness
arguments with `-- --ignored --exact builtin_baseline --test-threads=1 --nocapture`
and needs no BUILD_STD. Preserve old log labels; the reproduction labels above
are distinct from the recorded evidence.

## Fresh-native pairing

`native_svrapi_matches_wine` runs the entire installed API/policy baseline,
safely archives prior output, then invokes
`cargo run --locked --offline -p xtask -- svrapi-dll --target TRIPLE`.
For x86, `MPF_SVRAPI_RUNTIME_BUILD_STD=1` is mandatory and adds `--build-std`;
leave it unset for x64. Fresh outputs must be unmarked, bit-clear images at:

- `target/svrapi-runtime/svrapi.dll`
- `target/svrapi-runtime/i686/svrapi.dll`

The test compares two fresh-native API probes against source expectations and
builtin traces, then runs all 24 policy cases with the fresh candidate. The
focused command still runs **both entire API lanes and both policy matrices**;
the recorded run's 18 filtered tests are test-name filtering, not diagnostic suppression.
Passing integrated x86 and focused x64 artifacts contain `paired-summary.txt`.

Build requirements and standalone commands are in [PORTING.md](../PORTING.md#offline-build-and-confinement).
x64 needs installed Windows GNU `core`; x86 build-std uses installed Rust
`library/core` and `library/vendor` offline, subprocess-only `RUSTC_BOOTSTRAP=1`
and `-Z build-std=core`, without downloads or installed-source/workspace-lockfile
edits. The paired x64 test rejects BUILD_STD; the paired x86 test requires it.

## Full API and rejection contract

Each lane runs two independent probes. Each probe performs initial load plus
two reloads, matching all **3044 source-derived stdout lines**:

- Ordinary LoadLibraryA, never DONT_RESOLVE; exact resolved absolute path,
  matching machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code
  entry, prefer-native **clear**, no resource/TLS/bound/delay/CLR startup.
  Supported 512/4096 alignment is asserted but never printed. Exactly 20 named
  ordinal executable exports, no forwarders/entry aliases, nine missing names
  and three missing ordinals (0, 21, 65535).
- Exact resolved imports and real loader entry/IMAGE_IS_DLL/PROCESS_ATTACHED/
  NO_DLL_CALLS checked **before** manual IAT hooks. Repeated-load refcounts,
  joined worker thread, unload and registration removal checked per load.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls hook verifies attach-only dispatch, exact full-width
  argument, low BOOL 1 despite backend result, no pointer reads/writes,
  SP/frame/buffer guards, and nonattach preserved/attach backend-set last error.
- **120 stub catches + one local positive control**, through genuine nested
  caller `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess success
  adapters. Require exception `80000100`, flags 1, two persistent strings
  (`svrapi.dll` plus exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Recheck saved strings
  after clobbering retired stack frames, before unloading their DLL.
- Each export is invoked six times by name/ordinal across reloads, including
  **40 retry cases**. RaiseException IAT hook returns twice with the identical
  argument-array/string pointers, then really raises on call 3. No raised
  noncontinuable exception is resumed or unknown signature invented. Hooks restore.

Initial unwind totals: catches=81/stubs=80/retry=40/controls=1; each reload adds
20 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=121 stubs=120 retry=40 controls=1
```

Positive full API probes retain every stderr line: **122 x64** (path + 121 dispatcher lines) or
**243 WoW64** (path + 242). Validate exact names/order/count, nonzero PC,
address widths/space, consistent caller and `(kernelbase.dll+OFFSET)`. WoW64
keeps both transition and caller lines per exception. Only the checked module
path becomes `loaded module: <MODULE>` and absolute ASLR PCs become `<PC>`;
offsets/messages/order remain. CRLF-to-LF is the only other normalization.

Current negative controls require exit 91 and fully validated output for altered
prefer-native bit, entry (BOOL 2/no thread-disable), first export, and exception
module payload. Missing explicit native path requires empty stdout and exactly
one ordinary-load failure stderr line, proving no fallback. Builtin mutations
read-only overlay the **actual installed Wine file**, after kill **and** wait;
merely copying a marked builtin could redirect to installed bytes. An unchanged
unmarked reference must reproduce the full API trace under native-only loading.
Fresh-native mutations use its parsed RVAs, not Wine instruction offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xvrapi.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`svrapi failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/svrapi/replay-fixed.log)
passed **55 negatives**: altered **28/16**, missing **7/4** (x64/x86);
**31 positives (20/11)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/svrapi/helpers.log)
records **18 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## Complete real policy competition

Distinct C mode `probe.exe --policy ORDER` runs **24 cases per lane/architecture**:
builtin bit set/clear × candidate bit set/clear × six load orders.

| Order | Builtin bit set artificially | Builtin bit clear (source) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail with error 126 | fail with error 126 |

The candidate's bit does not determine the default winner. Source bit-clear
images are required **before** controlled policy mutation; all four default
combinations are actual live cases. A separate helper asserts the exact
ordinary default/bit-clear builtin row, not only a generic winner formula.

The regular unmarked candidate is installed in the private prefix's actual
`drive_c/windows/system32/svrapi.dll` (x64) or `syswow64/svrapi.dll` (x86).
C derives and validates the recognized Windows directory with
GetSystemDirectoryA/GetSystemWow64DirectoryA and loads that absolute Windows
path, avoiding the app-local no-version heuristic.

Default removes WINEDLLOVERRIDES; C requires absence. Explicit values are
`svrapi=n`, `svrapi=n,b`, `svrapi=b`, `svrapi=b,n`; disabled is the recognized
empty value **`svrapi=`**, never `svrapi=default/disabled`. WINEDLLPATH must be
absent. All three fresh-prefix registry files are audited for applicable
svrapi/*svrapi overrides; the harness installs none. Wineboot populates only
its private target-local prefix; no host registry is edited.

The marked competitor is a target-local controlled copy read-only bound over
**the actual installed Wine file**. Every case uses a fresh process. Kill
**and** wait follow init and each case, before changing files/overlays. Prefix
installation canonical-checks ancestors, unlinks old leaf symlinks/hardlinks,
and uses create-new without truncating linked host bytes.

Winner proof is actual mapped builtin marker/classification **and** FNV-1a64
over the mapped 64-byte DOS header, not pathname (identical for competitors).
Distinct 16-byte tags use unused e_res2 bytes [40..56]: `MPF-SVRAPI-NATIV` and
`MPF-SVRAPI-BUILT`. Marker at 64, e_lfanew, code/imports/exports are untouched.
Host expectations independently hash controlled files; raw hashes remain
unmasked. Also require observed bit, exports/imports/loader and unload/removal.
Baseline uses an unmarked installed reference as stand-in; the native lane uses
fresh builder bytes. Each lane's raw matrix is independently expected; hashes
of different images are not falsely compared for equality.

Each process has one stdout row. Loaded cases have one exact checked system-path
stderr line; disabled cases have empty stderr. Commands, expectations/results,
registry audits, fingerprints and complete 24-row matrices remain in artifacts.

## Confinement, compilation and archival

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines **every** Wine
command, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-backed
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; kill failure does not skip wait.
Compile/build also use shared confinement. Only candidate builds have explicit
nested-userns capability. No external writes, host installs or background jobs.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` checks canonical root/target/work/output ancestors and rejects
symlink/nonregular outputs, work escapes and every archive collision **before
rename** to `pre-build-svrapi.dll`. All RAII fixtures, including sockets and escape
sentinels, are beneath real repository target. Policy tests cover explicit
orders, source default, isolated bit mutation/fingerprints and prefix link safety.
The probe permits only explicit OS/CRT imports, not svrapi, netapi32, srvcli,
netutils or any other backend.

C uses strict Clang caller-SEH flags `-fms-extensions -std=c11 -O1 -Wall -Wextra
-Werror -Wshadow -Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW
GCC. x64 uses GNU target directly. The installed Clang's x86 GNU SEH-label issue
uses GNU preprocessing, MSVC-target compilation (same ABI), removal of optional
`.sxdata` only, and `_except_handler3` imported from msvcrt via dlltool with a
target-local absolute `--temp-prefix`: TMPDIR alone does not move dlltool's
intermediates out of its read-only working directory. No SEH registration/scope/unwind code is
patched. Bounds: build/probe/init/compile/shutdown 600/60/100/30/20 seconds,
plus three-second kill grace.

**svrapi-sized inventory portability fix:** 81 retained observations exceed an
x86 stack page; Clang's MSVC target emitted `_chkstk`, absent from the MinGW link.
Only reusable result storage is now static and reset each phase. Both actual
nested SEH frames, automatic guards, SP checks and post-unwind checks remain
unchanged. The single-threaded probe never invokes this storage concurrently.
Final baselines on both architectures use this same C source.

## Observed integrated evidence

Logs beneath `target/phase5-runner/` (failed logs are retained, never filtered):

| Log | Observed result |
| --- | --- |
| [`svrapi-live-x86-integrated.log`](../../../target/phase5-runner/svrapi-live-x86-integrated.log) | **19 passed**, 0 failed/ignored/filtered; standalone baseline and complete paired test |
| [`svrapi-live-x64-integrated.log`](../../../target/phase5-runner/svrapi-live-x64-integrated.log) | **FAILED: 18 passed, 1 failed**, 0 ignored/filtered; standalone baseline passed |
| [`svrapi-live-x64-paired-confirm.log`](../../../target/phase5-runner/svrapi-live-x64-paired-confirm.log) | Unchanged complete paired test **1 passed**, 18 filtered |
| [`svrapi-host-integrated.log`](../../../target/phase5-runner/svrapi-host-integrated.log) | **307 passed**: 3 runtime unit + 17 oracle helpers + 283 xtask unit + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`svrapi-model-contract.log`](../../../target/phase5-runner/svrapi-model-contract.log) | Portable library **3 passed**, not native proof |
| [`svrapi-clippy-integrated.log`](../../../target/phase5-runner/svrapi-clippy-integrated.log) | xtask/runtime/model all-targets `-D warnings` passed |

The 283 xtask passes include **14 svrapi builder tests**. Earlier standalone
compile, 17-helper, strict Clippy, formatting and installed-PE audits remain in
`svrapi-oracle-{compile,helpers-final,clippy-final,format}.log` and
`svrapi-installed-{x64,x86}-pe.log`; they are not substitutes for pairing.

Verified artifacts beneath `target/svrapi-runtime-live-oracle/`:

| Run | Directory |
| --- | --- |
| Passing x64 focused pairing | `paired-5-1797510692747710506/` |
| Passing x86 integrated pairing | `paired-8-1797510588181367705/` |
| Passing integrated x64 standalone baseline | `baseline-12-1797510539037867165/` |
| Passing integrated x86 standalone baseline | `baseline-8-1797510539044024225/` |
| Failed integrated x64 paired attempt | `paired-12-1797510583365709493/` |

Both passing paired runs have `paired-summary.txt`, a fresh candidate, and
`builtin/` plus `native/` lanes. **Each lane** has two exact **3044-line** stdout
traces and all **122 x64 / 243 WoW64 raw and normalized stderr lines per probe**.
Repeated and builtin/native normalized traces match. All five rejection controls
(altered bit/entry/export/payload and missing native) exit 91 in each lane;
the builtin lane's unchanged unmarked reference exits 0. `policy-reference/`
and `policy-native/` each match all 24 independently expected rows. Ordinary
source case `case-b0-n0-default.stdout` on both architectures is:

```text
policy loaded=1 marker=1 classification=builtin prefer_native=0 fingerprint=e58b43b2ec44292d loader=1 unload=1 absent=1
```

Observed baseline fingerprints: native `ba8ddf1151c8d9a9`, builtin
`e58b43b2ec44292d` (observations, not hardcoded expectations). Retained caller
offsets: x64 `kernelbase.dll+0004e7dc`, x86 `kernelbase.dll+0004b499`. Each final
baseline API lane had six successful kill/wait pairs. Each baseline policy lane had 26 pairs:
all waits returned 0; one final no-server kill returned the shared helper's
accepted status 1, all other kills returned 0. No wait was skipped.

### Retained failures and confirmation

Earlier final-source baseline logs `svrapi-baseline-x64-rerun2.log` and
`svrapi-baseline-x86-rerun.log` each passed 1 test (18 test-name-filtered).
Artifacts remain at `baseline-2-1797509981723010702/` and
`baseline-2-1797509916410080573/`, respectively. Failures and earlier runs are
intentionally retained, not overwritten or filtered:

1. `svrapi-baseline-x86.log`: initial C link failed on `_chkstk`, before any Wine
   command. Details remain in
   `baseline-2-1797509831055327376/link.stderr`. The result-storage change above
   fixed this; `svrapi-baseline-x86-rerun.log` passed completely.
2. `svrapi-baseline-x64.log`: initial baseline passed before the storage change.
   It is not substituted for final-source evidence.
3. `svrapi-baseline-x64-rerun.log`: after that change the full API passed, but
   policy `case-b1-n1-disabled` emitted an unexpected
   `Assertion 'close_nointr(fd) != -EBADF' ... safe_close(). Aborting.` stderr
   line despite correct `policy loaded=0 error=126` stdout and exit 0. Strict
   checking rejected it. All eight cleanup waits executed successfully; the
   final no-server kill was accepted status 1. Artifacts remain at
   `baseline-2-1797509915806387937/`.
4. One **unchanged** full x64 rerun (`svrapi-baseline-x64-rerun2.log`) passed.
   No diagnostic suppression or relaxed assertion was added.

5. `svrapi-live-x64-integrated.log`: standalone baseline passed, but
   `native_svrapi_matches_wine` failed strict stderr in
   `paired-12-1797510583365709493/policy-reference/case-b1-n0-n`. The process
   exited 0 with the exact expected stdout:

   ```text
   policy loaded=1 marker=0 classification=native prefer_native=0 fingerprint=ba8ddf1151c8d9a9 loader=1 unload=1 absent=1
   ```

   Raw stderr retained the verified path **and** the unexpected second line:

   ```text
   C:\windows\system32\svrapi.dll
   Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
   ```

   Failure was **before candidate build/native lane** (`build-candidate.status`
   absent); `cleanup=None` reports no cleanup error. The aggregate stays
   **FAILED: 18 passed, 1 failed**.
6. Unchanged focused `svrapi-live-x64-paired-confirm.log` passed the complete
   paired test (1 passed, 18 test-name-filtered), including both API lanes,
   controls and both policy matrices. No stderr filtering, diagnostic suppression
   or relaxed assertion was added. This is passing paired evidence, **not a
   green x64 aggregate**.

Only documentation was changed for this update; no Wine/build/commit was run.
Native Windows, working server APIs, legacy portable live-oracle success and
workspace-wide validation are not claimed. The portable library's three tests
are separate model evidence; **Phase 5 remains incomplete**.
