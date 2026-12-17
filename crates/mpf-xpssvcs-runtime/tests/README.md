# Independent xpssvcs.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Adapted from the committed wlanui test machinery. Expectations are constructed
from pinned sources, not recorded baseline output or runtime/builder imports.
See [PORTING](../PORTING.md) for the runtime, image and offline build contract.

## Source and installed-image contract

Both installed PE architectures were checked against the exact pinned spec:

| Ordinal | Unknown-signature code stub |
| --- | --- |
| 1 | `CreateContainerConsumer` |
| 2 | `CreateContainerProducer` |
| 3 | `CreateReachPackageReceiver` |
| 4 | `CreateReachPackageSender` |
| 5 | `CreateSeekableBuffer` |
| 6 | `CreateStreamReceiverOnFileHandle` |
| 7 | `CreateStreamSenderOnFileHandle` |
| 8 | `CreateStreamSenderOnIStream` |
| 9 | `DDLogHelper` |

There is no XPS implementation, module-specific C/logger, resource or TLS.
Actual resolved imports must be exactly `kernel32.dll!DisableThreadLibraryCalls`
and `RaiseException`. The default winecrt0 BOOL entry calls the former only for
exact process attach (reason 1), ignores its return/reserved, and returns BOOL 1.
`EXTRADLLFLAGS = -Wb,--prefer-native` requires DllCharacteristics bit **0x10**
at **PE + 0x5e**. Positive probes require it; only policy-negative copies clear
it. Fresh native candidates must not carry a Wine builtin marker.

Setup checks ten SHA256s beneath `target/wine`:
`dlls/xpssvcs/{Makefile.in,xpssvcs.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}`, and `server/mapping.c`.
Makefile and spec text are also exact-checked. No implementation source is
compiled or imported into the independent probe.

## Running the integrated oracle

Package, lockfile and `xpssvcs-dll` CLI integration are complete. From
`/home/neo/dev/mustum`, use the existing bounded offline runner: it keeps
HOME/XDG/temp/build artifacts under repository `target/`, supplies direct
installed Cargo/`MPF_CARGO` and seeded offline state, and disables automatic
toolchain installation. Only `target/` is writable; no network or host installs.

```sh
# Current host helpers: 16 expected, two live tests ignored.
python3 -B target/phase5-runner/run.py 90 xpssvcs-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-xpssvcs-runtime --test live_runtime_oracle

# Current full x64 suite: baseline + paired + helpers (18 tests expected).
python3 -B target/phase5-runner/run.py 900 xpssvcs-doc-live-x64 \
  MPF_XPSSVCS_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-xpssvcs-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture

# Current full x86/WoW64 suite: 18 tests expected; offline core rebuild required.
python3 -B target/phase5-runner/run.py 900 xpssvcs-doc-live-x86 \
  MPF_XPSSVCS_RUNTIME_LIVE=1 MPF_XPSSVCS_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_XPSSVCS_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-xpssvcs-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture
```

Exactly `MPF_XPSSVCS_RUNTIME_LIVE=1` enables the two ignored tests. TARGET defaults
to `x86_64-pc-windows-gnu`; the only other value is `i686-pc-windows-gnu`. Both
use private win64/WoW64 prefixes. To run only the installed baseline, replace
the test-harness arguments with `-- --ignored --exact builtin_baseline --nocapture`;
that single test does not need BUILD_STD. Do not run Wine outside confinement.
Run live suites serially: they archive/rebuild shared per-architecture outputs.

## Fresh-native pairing

`native_xpssvcs_matches_wine` runs the full installed API/policy baseline first,
safely archives prior output, then executes
`cargo run --locked --offline -p xtask -- xpssvcs-dll --target TRIPLE`.
For x86, `MPF_XPSSVCS_RUNTIME_BUILD_STD=1` is mandatory and adds `--build-std`;
leave it unset for x64. See [offline prerequisites](../PORTING.md#offline-build-and-confinement):
x64 uses installed Windows GNU core; x86 rebuilds core offline from installed
Rust sources/vendor with subprocess-only `RUSTC_BOOTSTRAP=1`, no downloads or
installed-source/workspace-lockfile edits. Fresh outputs:

- `target/xpssvcs-runtime/xpssvcs.dll`
- `target/xpssvcs-runtime/i686/xpssvcs.dll`

It checks two fresh-native API traces against source expectations and the two
builtin traces, then runs the entire policy matrix using fresh candidate bytes.
Both integrated architectures have passed; see [evidence](#observed-integrated-evidence).

## Forced API parity and controls

Each lane runs two independent full probes. Each probe performs initial load
and two reloads; all **2967 stdout lines** must equal the source-derived model:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact resolved absolute path,
  matching machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, executable
  nonexported entry, prefer-native bit set, no resource/TLS/bound/delay/CLR
  startup. Supported 512/4096 alignments are checked but not printed. Exactly
  nine named ordinal executable exports, no forwarders/entry aliases, nine
  missing names and three missing ordinals.
- Exact resolved imports and real loader entry/IMAGE_IS_DLL/PROCESS_ATTACHED/
  NO_DLL_CALLS checked **before** manual IAT hooks; repeated-load refcounts,
  joined worker thread, unload and registration removal checked per load.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook verifies attach-only dispatch, exact
  full-width argument, low BOOL 1 regardless of backend result, no pointer
  reads/writes, SP/frame/buffer guards, and preserved nonattach/backend-set
  attach last error. All hooks restore.
- **54 stub catches + one positive local control**, using actual nested caller
  `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess success adapters.
  Verify exception `80000100`, noncontinuable flags 1, two persistent strings
  (`xpssvcs.dll` plus exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Recheck retained
  strings after clobbering retired stack frames.
- Each export is invoked six times by name/ordinal across reloads, including
  **18 retry cases**. The RaiseException IAT hook returns twice with identical
  argument-array/string pointers, then really raises on call 3. This does not
  resume a raised noncontinuable exception or invent stub signatures.

Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=55 stubs=54 retry=18 controls=1
```

**Positive full API probes retain every stderr line:** 56 x64 (path + 55 dispatcher lines),
or 111 WoW64 lines (path + 110). Check names/order/count, nonzero PC, address
width/space, consistent caller, and exact `(kernelbase.dll+OFFSET)`. WoW64 keeps
both the 16-digit transition and 8-digit caller line per exception. Only the
checked path becomes `loaded module: <MODULE>` and absolute ASLR PCs become
`<PC>`; offsets/messages/order remain. CRLF-to-LF is the only other normalization.

Altered entry (BOOL 2/no thread-disable), first export, exception module string,
and missing explicit native path are current rejection controls (exit 91). Missing
native stdout must be empty and stderr exactly one load-failure line, proving
no fallback. Builtin mutations overlay the **actual installed file** read-only,
only after wineserver kill **and** wait. A copied marked builtin alone could
redirect to installed bytes. An unchanged unmarked reference must reproduce
the full trace using native-only loading. Fresh-native mutations use its own
parsed RVAs, not reference instruction offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xpssvcs.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`xpssvcs failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/xpssvcs/replay-fixed.log)
passed **48 negatives**: altered **21/15**, missing **7/5** (x64/x86);
**33 positives (19/14)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/xpssvcs/helpers.log)
records **16 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## Real prefer-native competition

The distinct C mode `probe.exe --policy ORDER` runs **24 cases per lane and
architecture**: both builtin and candidate bit set/clear × six load orders.

| Order | Builtin bit set | Builtin bit clear |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail with error 126 | fail with error 126 |

The native candidate's bit does **not** determine the default winner. All four
default combinations are actual live controls, not just static checks.

The candidate is a regular unmarked file in the private prefix's real
`drive_c/windows/system32/xpssvcs.dll` (x64) or `syswow64/xpssvcs.dll` (x86).
C derives/validates that recognized Windows directory with GetSystemDirectoryA
or GetSystemWow64DirectoryA and loads the absolute Windows path. This avoids
the app-local no-version heuristic in pinned `get_load_order`.

Default **removes WINEDLLOVERRIDES**; C checks absence. Other values are
`xpssvcs=n`, `xpssvcs=n,b`, `xpssvcs=b`, `xpssvcs=b,n`, and disabled is the
recognized empty module value **`xpssvcs=`**, never `xpssvcs=disabled/default`.
No WINEDLLPATH is used; C checks absence. All three fresh-prefix registry files
are audited for applicable xpssvcs/*xpssvcs overrides. No registry is written.

The installed marked competitor is a target-local controlled copy read-only
bound **over the actual installed Wine file**. Each case is a fresh process;
kill **and** wait occur after init and every case, before changing either file
or overlay. The prefix installer canonical-checks ancestors and unlinks leaf
symlinks/hardlinks before create-new, never truncating linked host bytes.

Pathname alone cannot identify the winner. C checks the actual mapped builtin
marker/classification **and** FNV-1a64 fingerprint over the mapped 64-byte DOS
header. Competitors get distinct 16-byte tags in unused `e_res2` bytes [40..56]:
`MPF-XPSSVCS-NATV` / `MPF-XPSSVCS-BULT`. Tags leave marker at 64, e_lfanew,
code/imports/exports untouched. Host expectations hash the controlled files
independently. Raw hashes are retained, never normalized; also check observed
prefer bit, exact exports/imports/loader and unload/registration removal.
Baseline uses an unmarked installed reference as the stand-in; the paired
native lane uses fresh builder bytes. Different images' fingerprints are not
falsely compared for equality: each raw matrix is independently expected.

Each process emits one stdout row. Loaded cases have exactly one checked
system-path stderr line; disabled cases have empty stderr. Every command,
case-specific expectation/result, fingerprint, registry audit and aggregate
24-row expected/observed trace remains in artifacts.

## Safety and compilation

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines **all** Wine
commands, including version/init/cleanup, with bwrap/timeout, private network,
cleared environment, read-only host/source except `target/`, target-backed
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; wait is not skipped when kill fails.
No external writes, host installations or background jobs. Compile/build also
use the shared confinement; only candidate builds get nested-userns capability.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` rejects noncanonical target/work/output ancestors, symlink or
nonregular outputs, work escapes and **all archive collisions before rename**
to `pre-build-xpssvcs.dll`. Seven RAII tests put every fixture, even sockets and
escape sentinels, under real repository target. Policy tests cover source orders,
isolated bit mutation/raw fingerprints, and prefix symlink/hardlink safety.

C compiles with strict Clang caller-SEH flags: `-fms-extensions -std=c11 -O1
-Wall -Wextra -Werror -Wshadow -Wstrict-prototypes -Wmissing-prototypes`, then
matching MinGW GCC. x64 uses the GNU target directly. For the installed Clang's
x86 GNU SEH-label issue, x86 preprocesses with GNU headers, compiles with the
MSVC target (same ABI), removes only optional `.sxdata`, and imports
`_except_handler3` from msvcrt via dlltool with an **absolute target-local
`--temp-prefix`**. TMPDIR alone does not relocate dlltool's intermediate files;
the explicit prefix keeps them under `target/` even with a read-only repository
working directory. No SEH registration, scope table or unwind code is patched. Probe imports
allow only explicit OS/CRT dependencies; xpssvcs and XPS backends are denied.
Build/probe/init/compile/shutdown bounds are 600/60/100/30/20 seconds plus
three-second kill grace.

## Observed integrated evidence

Inspected logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| `xpssvcs-live-x64-rerun.log` | **17 passed**, 0 failed/ignored/filtered: baseline + paired + helpers |
| `xpssvcs-live-x86-integrated.log` | **17 passed**, 0 failed/ignored/filtered: baseline + paired + helpers |
| `xpssvcs-host-focused.log` | **275 passed**: 3 runtime unit + 15 oracle helper + 253 xtask unit + 4 CLI; 2 live ignored, 1 xtask filtered |
| `xpssvcs-model-contract.log` | Portable library target passed (0 tests); **2 export-contract tests passed** |
| `xpssvcs-clippy-integrated.log` | xtask/runtime/model all-targets Clippy `-D warnings` passed |

The 253 xtask unit passes include **14 xpssvcs builder tests**. These host/model
results are distinct from live proof. Earlier installed audits and direct
rustc/Clippy/helper logs remain under the same runner directory, as do the
passing `xpssvcs-baseline-x64.log` and `xpssvcs-baseline-x86-rerun.log`.

Passing integrated artifacts beneath `target/xpssvcs-runtime-live-oracle/`:

| Architecture | Separate baseline | Paired baseline + fresh native |
| --- | --- | --- |
| x64 | `baseline-12-1797507894276615379/` | `paired-12-1797507932693357290/` |
| x86/WoW64 | `baseline-5-1797507780919142634/` | `paired-5-1797507813419480795/` |

Each paired directory retains `paired-summary.txt`, `build-candidate.*`,
`pre-build-xpssvcs.dll`, `fresh-candidate.dll`, ten source-hash checks and the
compiled independent probe. Its `builtin/` and `native/` each have two exact
**2967-line** stdout traces, **56 x64 / 111 WoW64** raw and normalized stderr
lines per probe, and rejecting entry/export/payload/missing-path controls.
The builtin lane also proves unchanged unmarked-reference loading. Its
`policy-reference/` and `policy-native/` each retain **24 exact matching rows**
in `policy-expected.txt` / `policy-observed.txt`, raw per-case stdout/stderr,
fingerprints, registry audits and kill/wait results. DLL outputs remain at
`target/xpssvcs-runtime/xpssvcs.dll` and `target/xpssvcs-runtime/i686/xpssvcs.dll`.

### Retained failures and unchanged reruns

- Original `xpssvcs-baseline-x86.log`: the API lane passed, but policy-reference
  `case-b1-n0-n` emitted an extra
  `Assertion 'close_nointr(fd) != -EBADF' ... safe_close(). Aborting.` stderr
  line after the correct path despite correct stdout and process exit 0. Strict
  checking rejected it; cleanup still killed/waited. The complete unchanged
  baseline rerun passed. Failed artifacts:
  `target/xpssvcs-runtime-live-oracle/baseline-2-1797507148722873837/`;
  passing rerun: `baseline-2-1797507195256418484/` beneath the same root.
- First `xpssvcs-live-x64-integrated.log`: **16 passed, 1 failed**. Paired
  `policy-native/case-b0-n0-b_n` emitted the same extra assertion despite correct
  stdout and exit 0; cleanup succeeded. Failed artifacts:
  `target/xpssvcs-runtime-live-oracle/paired-5-1797507811434697530/`.
  The full unchanged rerun passed all 17 tests as recorded above.

Both failures and successful reruns are retained. No assertion filtering,
relaxed stderr checks or source changes were used to pass.

Initial `xpssvcs-host-integrated.log` failed the untouched legacy portable
`live_wine_rows_match_the_model_for_every_named_stub_export` test: its required
`target/oracle/wine-build/dlls/xpssvcs/x86_64-windows/xpssvcs.dll` fixture was
missing. No legacy live success is claimed; the focused host/model checks and
new sandboxed paired proof are separate from that old fixture requirement.

No Wine was run for this documentation update. Native Windows execution, XPS
functionality, workspace-wide validation and global coverage are not claimed;
**Phase 5 remains incomplete.**
