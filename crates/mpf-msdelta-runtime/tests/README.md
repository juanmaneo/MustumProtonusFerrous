# Independent msdelta.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Adapted from committed xpssvcs tests (`bcc5884`). Expectations are independently
constructed from pinned sources, not recorded stdout or runtime/builder imports.
See [PORTING](../PORTING.md) for the runtime, image and offline build contract.

## Exact source contract

The spec and installed x64/x86 PE tables agree on these **unknown-signature code
stubs**, not implemented delta/compression APIs or data exports:

| Ordinal | Name |
| --- | --- |
| 1 | `ApplyDeltaA` |
| 2 | `ApplyDeltaB` |
| 3 | `ApplyDeltaProvidedB` |
| 4 | `ApplyDeltaW` |
| 5 | `CreateDeltaA` |
| 6 | `CreateDeltaB` |
| 7 | `CreateDeltaW` |
| 8 | `DeltaFree` |
| 9 | `DeltaNormalizeProvidedB` |
| 10 | `GetDeltaInfoA` |
| 11 | `GetDeltaInfoB` |
| 12 | `GetDeltaInfoW` |
| 13 | `GetDeltaSignatureA` |
| 14 | `GetDeltaSignatureB` |
| 15 | `GetDeltaSignatureW` |

No module C/logger, resources or TLS are expected. Actual resolved module
imports must be exactly `kernel32.dll!DisableThreadLibraryCalls` and
`RaiseException`. Default winecrt0 DllMain calls the former only for exact
process attach (reason 1), ignores its return and reserved pointer, and returns
low BOOL 1. `EXTRADLLFLAGS = -Wb,--prefer-native` requires DllCharacteristics bit
**0x10 at PE + 0x5e**. Positive probes require it; only explicit policy-negative
copies may clear it. Fresh native candidates must be unmarked.

Setup checks the following cached SHA256s beneath `target/wine`, and separately
checks exact Makefile/spec text. All ten checks passed in both live baselines:

| Pinned source | SHA256 |
| --- | --- |
| `dlls/msdelta/Makefile.in` | `1711d52867c55476e56d609f0edcedb2bf4ff421856e639479c733ff70ac1cf3` |
| `dlls/msdelta/msdelta.spec` | `1b200302313e882c652e8bc2503dfdc51cddc20a620d9d206fecbdc19566f492` |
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

Package, lockfile and `msdelta-dll` CLI integration are complete. From
`/home/neo/dev/mustum`, use the existing bounded offline runner: it keeps
HOME/XDG/temp/build artifacts below repository `target/`, supplies direct
installed Cargo/`MPF_CARGO` and seeded offline state, and disables automatic
toolchain installation. Host/source stay read-only except `target/`; no network
or host installs. Run live suites serially because they archive/rebuild shared
per-architecture outputs. Never run Wine outside confinement.

```sh
# Current host helpers: 16 expected, two live tests ignored.
python3 -B target/phase5-runner/run.py 90 msdelta-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-msdelta-runtime --test live_runtime_oracle

# Current x64 aggregate: 18 tests expected; recorded pre-backport run passed 17.
python3 -B target/phase5-runner/run.py 900 msdelta-doc-live-x64 \
  MPF_MSDELTA_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-msdelta-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture

# Current x86 aggregate: 18 tests expected; both recorded 17-test attempts FAILED.
python3 -B target/phase5-runner/run.py 900 msdelta-doc-live-x86 \
  MPF_MSDELTA_RUNTIME_LIVE=1 MPF_MSDELTA_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_MSDELTA_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-msdelta-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture

# Reproduce focused x86 pairing; the recorded unchanged confirmation passed 1/1.
# This test itself runs complete builtin AND fresh-native API/policy lanes.
python3 -B target/phase5-runner/run.py 900 msdelta-doc-paired-confirm-x86 \
  MPF_MSDELTA_RUNTIME_LIVE=1 MPF_MSDELTA_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_MSDELTA_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-msdelta-runtime --test live_runtime_oracle \
  -- --ignored --exact native_msdelta_matches_wine --test-threads=1 --nocapture
```

Exactly `MPF_MSDELTA_RUNTIME_LIVE=1` enables the two ignored tests. TARGET defaults
to `x86_64-pc-windows-gnu`; the only alternative is `i686-pc-windows-gnu`. Both
use private win64/WoW64 prefixes. To run only the separate installed baseline,
replace the test-harness arguments with
`-- --ignored --exact builtin_baseline --test-threads=1 --nocapture`; this does
not need BUILD_STD. Test-name selection never relaxes stderr or source checks.

## Fresh-native pairing

`native_msdelta_matches_wine` runs the entire installed API/policy baseline,
safely archives prior output, then invokes
`cargo run --locked --offline -p xtask -- msdelta-dll --target TRIPLE`.
For x86, `MPF_MSDELTA_RUNTIME_BUILD_STD=1` is mandatory and adds `--build-std`;
leave it unset for x64. See [offline prerequisites](../PORTING.md#offline-build-and-confinement):
x64 needs installed Windows GNU core; x86 rebuilds core offline from installed
Rust sources/vendor with subprocess-only `RUSTC_BOOTSTRAP=1`, no downloads or
installed-source/workspace-lockfile edits. Fresh outputs:

- `target/msdelta-runtime/msdelta.dll`
- `target/msdelta-runtime/i686/msdelta.dll`

It compares two fresh-native API probes against both source expectations and
the builtin traces, then runs a complete policy matrix with the fresh candidate.
Pairing passed on both architectures; **neither x86 aggregate passed**. See
[observed evidence](#observed-integrated-evidence) for the exact per-test results.

## Forced API parity and negative controls

Each lane runs two independent full probes. Each probe performs initial load
and two reloads, matching all **3009 source-derived stdout lines**:

- Ordinary LoadLibraryA, never DONT_RESOLVE; exact resolved absolute path,
  matching machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, executable
  nonexported entry, prefer-native bit set, no resource/TLS/bound/delay/CLR
  startup. Supported 512/4096 alignments are checked but not printed. Exactly
  15 named ordinal executable exports, no forwarders/entry aliases, nine
  missing names and three missing ordinals (0, 16, 65535).
- Exact resolved imports and real loader entry/IMAGE_IS_DLL/PROCESS_ATTACHED/
  NO_DLL_CALLS checked **before** manual IAT hooks. Repeated-load refcount,
  joined worker thread, unload and registration removal checked per load.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook verifies attach-only dispatch, the exact
  full-width argument, low BOOL 1 regardless of backend result, no pointer
  reads/writes, SP/frame/buffer guards, and preserved nonattach/backend-set
  attach last error. All hooks restore.
- **90 stub catches + one positive local control**, using genuine nested caller
  `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess success adapters.
  Check exception `80000100`, noncontinuable flags 1, two persistent strings
  (`msdelta.dll` plus exact export name), abnormal finally, both frames' guards,
  SP restoration, continuation and continued DLL/OS usability. Recheck saved
  strings after clobbering retired stack frames.
- Every export is invoked six times by name/ordinal across reloads, including
  **30 retry cases**: the RaiseException IAT hook returns twice with identical
  argument-array/string pointers, then genuinely raises on call 3. No raised
  noncontinuable exception is resumed and no stub signature is invented.

Initial unwind totals are catches=61/stubs=60/retry=30/controls=1; each reload
adds 15 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=91 stubs=90 retry=30 controls=1
```

**Positive full API probes retain all stderr:** 92 x64 lines (path + 91 dispatcher lines), or 183
WoW64 lines (path + 182). Check names/order/count, nonzero PC, address widths/
space, consistent caller, and exact `(kernelbase.dll+OFFSET)`. WoW64 retains
both the 16-digit transition and 8-digit caller line per exception. Only the
checked module path becomes `loaded module: <MODULE>` and absolute ASLR PCs
become `<PC>`; offsets, full messages and order remain. CRLF-to-LF is the only
other normalization. No diagnostic is suppressed or dropped.

Altered entry (BOOL 2/no thread-disable), first export and exception-module
payload must now each fail with exit 91 and fully validated output. Missing
explicit native path must fail with exit 91, empty stdout and exactly one
load-failure stderr line, proving no fallback. Builtin mutations read-only
overlay the **actual installed file**, only after wineserver kill **and** wait:
a copied marked builtin alone can redirect to installed bytes. An unchanged
unmarked reference must reproduce the complete API trace under native-only
loading. Native mutations use the candidate's parsed RVAs, not Wine code offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xsdelta.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`msdelta failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/msdelta/replay-fixed.log)
passed **48 negatives**: altered **12/24**, missing **4/8** (x64/x86);
**33 positives (11/22)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/msdelta/helpers.log)
records **16 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## Real prefer-native competition

Distinct C mode `probe.exe --policy ORDER` runs **24 cases per lane/architecture**:
builtin bit set/clear × native bit set/clear × six load orders.

| Order | Builtin bit set | Builtin bit clear |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail with error 126 | fail with error 126 |

The candidate's own bit does **not** control the default winner. All four
default combinations are live controls, not merely static PE checks.

The regular unmarked candidate lives in the private prefix's actual
`drive_c/windows/system32/msdelta.dll` (x64) or `syswow64/msdelta.dll` (x86).
C derives/validates the recognized directory with GetSystemDirectoryA or
GetSystemWow64DirectoryA, then loads the absolute Windows path. This skips
the app-local no-version heuristic in pinned get_load_order.

Default **removes WINEDLLOVERRIDES**; C requires absence. Other values are
`msdelta=n`, `msdelta=n,b`, `msdelta=b`, `msdelta=b,n`; disabled is the recognized
empty module value **`msdelta=`**, never `msdelta=default/disabled`.
No WINEDLLPATH is used; C checks absence. All three fresh-prefix registry files
are audited for applicable msdelta/*msdelta overrides. The harness installs no
registry overrides or host registry changes; Wineboot populates its own private
target-local prefix only.

The marked installed competitor is a target-local controlled copy read-only
bound **over the actual installed Wine file**. Every case uses a fresh process.
Kill **and** wait follow init and every case, before changing files/overlays.
The prefix installer canonical-checks ancestors and unlinks leaf symlinks or
hardlinks before create-new, never truncating linked host bytes.

Pathname alone does not prove the winner. C checks the actual mapped builtin
marker/classification **and** an FNV-1a64 fingerprint over the mapped 64-byte DOS
header. Distinct 16-byte identity tags occupy unused e_res2 bytes [40..56]:
`MPF-MSDELTA-NATV` / `MPF-MSDELTA-BULT`. Tags leave marker at 64, e_lfanew and
code/imports/exports untouched. Host expectations independently hash controlled
files; raw hashes are retained, not normalized. Also check observed prefer bit,
exact exports/imports/loader and successful unload/registration removal.
Baseline uses an unmarked installed reference as the native stand-in; the paired
native lane uses fresh builder bytes. Each lane's raw matrix is independently
expected; different images' fingerprints are not falsely required to be equal.

Each process emits one stdout row. Loaded cases have exactly one checked
system-path stderr line; disabled cases have empty stderr. Commands, individual
expectations/results, registry audit, fingerprints and the 24-row aggregate
expected/observed matrix all remain in artifacts.

## Safety, compilation and host tests

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines **every** Wine
command, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-backed
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; wait is attempted if kill fails.
Compile/build also use shared confinement. Only candidate builds get the
explicit nested-userns capability. No external writes, host installations or
background jobs. Trusted tools/no concurrent hostile repo mutation are assumed.

`data/archive.rs` checks canonical target/work/output ancestors and rejects
symlink/nonregular outputs, work escapes and **every archive collision before
rename** to `pre-build-msdelta.dll`. Seven RAII archive tests put all fixtures,
including sockets and escape sentinels, under real repository target. Additional
policy tests cover source orders, isolated bit changes/fingerprint stability,
and prefix symlink/hardlink safety. Helper tests cover all 15 exports, exact
inventory/counts, strict diagnostics and import allowlisting. The probe imports
only explicit OS/CRT dependencies; msdelta, mspatcha/mspatchc, cabinet and any
other backend are rejected.

C uses strict Clang caller-SEH flags: `-fms-extensions -std=c11 -O1 -Wall -Wextra
-Werror -Wshadow -Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW
GCC. x64 uses the GNU target directly. For the installed Clang's x86 GNU
SEH-label issue, x86 preprocesses with GNU headers, compiles with the MSVC
target (same ABI), removes only optional `.sxdata`, then imports `_except_handler3`
from msvcrt via dlltool with a target-local absolute `--temp-prefix`. TMPDIR
alone does not relocate dlltool's intermediates; the explicit prefix keeps
them below `target/` with a read-only working directory. No SEH registration,
scope table or unwind code is patched. Build/probe/init/compile/
shutdown bounds are 600/60/100/30/20 seconds plus three-second kill grace.

## Observed integrated evidence

Inspected logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| `msdelta-live-x64-integrated.log` | **17 passed**, 0 failed/ignored/filtered: separate baseline + complete paired test + helpers |
| `msdelta-live-x86-integrated.log` | **FAILED: 16 passed, 1 failed**; `builtin_baseline` failed, `native_msdelta_matches_wine` passed |
| `msdelta-live-x86-rerun.log` | **FAILED: 16 passed, 1 failed**; `builtin_baseline` passed, `native_msdelta_matches_wine` failed in reference policy |
| `msdelta-live-x86-paired-confirm.log` | **1 passed**, 0 failed/ignored, 16 filtered; unchanged complete paired test passed both lanes |
| `msdelta-host-integrated.log` | **290 passed**: 3 runtime unit + 15 oracle helper + 268 xtask unit + 4 CLI; 2 live ignored, 1 xtask filtered |
| `msdelta-model-contract.log` | Portable **`--lib`: 6 passed**, 0 failed/ignored/filtered |
| `msdelta-clippy-integrated.log` | xtask/runtime/model all-targets Clippy `-D warnings` passed |

The 268 xtask unit passes include **14 msdelta builder tests**. Portable library
checks are not native proof or legacy portable live-oracle success. Earlier
`msdelta-baseline-x64.log` / `msdelta-baseline-x86.log` each passed their single
installed baseline (16 filtered); their artifacts remain at
`baseline-2-1797508373449961181/` / `baseline-2-1797508375404224092/` beneath the
oracle root below. Installed audits and standalone helper/compiler logs remain
under the runner directory.

Passing integrated artifacts beneath `target/msdelta-runtime-live-oracle/`:

| Run | Artifact directory |
| --- | --- |
| x64 separate baseline | `baseline-12-1797508893539714197/` |
| x64 paired | `paired-12-1797508941101272148/` |
| x86 paired inside the first failed aggregate | `paired-8-1797508941694430427/` |
| x86 separate baseline inside the failed aggregate rerun | `baseline-5-1797509076583542688/` |
| x86 focused paired confirmation | `paired-5-1797509170459680097/` |

The passing paired artifacts for both architectures were also independently
validated by a reviewer. Each retains `paired-summary.txt`, `build-candidate.*`,
`pre-build-msdelta.dll`, `fresh-candidate.dll`, ten source-hash checks and the
independent probe. Each `builtin/` and `native/` has two exact **3009-line**
stdout traces and **92 x64 / 183 WoW64** raw/normalized stderr lines per probe.
Entry/export/payload/missing-native controls each returned 91; the builtin
lane's unchanged unmarked reference returned 0. Each `policy-reference/` and
`policy-native/` retains **24 exact matching rows** in `policy-expected.txt` /
`policy-observed.txt`, per-case raw stdout/stderr, fingerprints, registry audits
and kill/wait results. DLL outputs remain at `target/msdelta-runtime/msdelta.dll`
and `target/msdelta-runtime/i686/msdelta.dll`.

### Retained x86 failures and confirmation

Both aggregate attempts remain **FAILED**, not merged into a claimed 17/17 pass:

1. `msdelta-live-x86-integrated.log`: **16 passed, 1 failed**, no ignored or
   filtered tests. Standalone `builtin_baseline` failed in
   `policy-reference/case-b0-n0-n_b`. Its API lane passed; the complete paired
   test also passed separately in this same aggregate. Failed baseline artifacts:
   `target/msdelta-runtime-live-oracle/baseline-8-1797508893546398492/`.
2. `msdelta-live-x86-rerun.log`: **16 passed, 1 failed**, no ignored or filtered
   tests. Standalone `builtin_baseline` passed. `native_msdelta_matches_wine`
   failed in its installed `policy-reference/case-b1-n0-n_b`, before the fresh
   candidate build/native lane. Failed paired artifacts:
   `target/msdelta-runtime-live-oracle/paired-5-1797509123095995466/`.

In both failed cases, stdout exactly matched its per-case expectation and the
process exited 0, but stderr contained the correct
`C:\windows\syswow64\msdelta.dll` path followed by this unexpected second line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

Strict stderr checks rejected it; cleanup reported no error. Both failed logs
and raw artifacts remain retained, without filtering, suppression or relaxed
checks. The unchanged focused `msdelta-live-x86-paired-confirm.log` then passed
**1/1** with **16 other tests filtered by name**. It reran complete builtin and
fresh-native API/policy lanes, not just the native half or selected policy cases.
It does not turn either failed aggregate into a pass. No successful all-17 x86
aggregate is claimed.

No Wine or builds were run for this documentation update. Native Windows,
actual delta functionality, legacy portable live-oracle success, workspace-wide
validation and global coverage are not claimed; **Phase 5 remains incomplete.**
