# Independent dhcpcsvc6.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness for Wine **11.22**, pinned
at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Expectations come from the
pinned spec, winecrt0 helpers and loader sources, not the runtime implementation
or recorded output. The tests import no implementation/model code.

**Status:** complete fresh-native pairing passed on both architectures: x86's
integrated suite passed **19 tests**; x64's integrated aggregate **FAILED,
18 passed/1 failed**, followed by a passing unchanged focused paired test.
The x64 failure and artifacts remain retained; this is **not a green x64 full
suite**. Both earlier standalone installed baselines passed first attempt.
See [observed evidence](#observed-integrated-evidence) and the
[native runtime port](../PORTING.md).

## Source contract and inventory

`dlls/dhcpcsvc6/Makefile.in` contains `EXTRADLLFLAGS = -Wb,--prefer-native`.
Unlike svrapi, both the installed reference and the fresh native must have
DllCharacteristics bit **0x10 at PE + 0x5e set**. The API negative preference
control clears that bit and must fail. Policy cases deliberately toggle both
competitors' bits independently; they do not relax the initial source check.

There is no module C, resource, TLS or module-specific logger. Exactly two
module imports are allowed, both from kernel32: `DisableThreadLibraryCalls`
and `RaiseException`. The default winecrt0 BOOL entry calls the former only
for reason 1, ignores its result and the reserved pointer, and returns low
BOOL 1. These are ordinary DLL checks, not driver-entry checks.

The pinned spec and installed x64/x86 images agree on all **22 named,
unknown-signature raising CODE stubs**:

| Ordinal | Name |
| --- | --- |
| 1 | Dhcpv6AcquireParameters |
| 2 | Dhcpv6CApiCleanup |
| 3 | Dhcpv6CApiInitialize |
| 4 | Dhcpv6CancelOperation |
| 5 | Dhcpv6EnableDhcp |
| 6 | Dhcpv6EnableTracing |
| 7 | Dhcpv6FreeLeaseInfo |
| 8 | Dhcpv6FreeLeaseInfoArray |
| 9 | Dhcpv6GetTraceArray |
| 10 | Dhcpv6GetUserClasses |
| 11 | Dhcpv6IsEnabled |
| 12 | Dhcpv6QueryLeaseInfo |
| 13 | Dhcpv6QueryLeaseInfoArray |
| 14 | Dhcpv6ReleaseParameters |
| 15 | Dhcpv6ReleasePrefix |
| 16 | Dhcpv6ReleasePrefixEx |
| 17 | Dhcpv6RenewPrefix |
| 18 | Dhcpv6RenewPrefixEx |
| 19 | Dhcpv6RequestParams |
| 20 | Dhcpv6RequestPrefix |
| 21 | Dhcpv6RequestPrefixEx |
| 22 | Dhcpv6SetUserClass |

All ten cached source SHA-256 pins are checked before live testing:

```text
dlls/dhcpcsvc6/Makefile.in
fb3dcc89e773c18b5e48d3f53b397f1c38368e29a8b722b73e3df212b77a6185
dlls/dhcpcsvc6/dhcpcsvc6.spec
e6e18216077d27b970b8a41c6ba58dd2940d09eadee7c429920f748d4849f4a7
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

## Running the integrated oracle

Run from `/home/neo/dev/mustum`. The existing bounded offline runner keeps
HOME/XDG/temp/cache/build state under repository `target/`, uses direct
installed tools and seeded Cargo state, and disables network/automatic
toolchain installation. Use distinct log labels to preserve recorded evidence.
Current host-only helpers (18 expected, two live tests ignored):

```sh
python3 -B target/phase5-runner/run.py 120 dhcpcsvc6-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-dhcpcsvc6-runtime --test live_runtime_oracle
```

Current full suites contain 18 helpers plus baseline and pairing (20 tests expected):

```sh
python3 -B target/phase5-runner/run.py 900 dhcpcsvc6-doc-live-x64 \
  MPF_DHCPCSVC6_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-dhcpcsvc6-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 dhcpcsvc6-doc-live-x86 \
  MPF_DHCPCSVC6_RUNTIME_LIVE=1 MPF_DHCPCSVC6_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_DHCPCSVC6_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-dhcpcsvc6-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1 --nocapture
```

The recorded x86 aggregate passed 19/19; the recorded x64 aggregate **failed
18 passed/1 failed**. To reproduce the subsequent complete focused paired test:

```sh
python3 -B target/phase5-runner/run.py 900 dhcpcsvc6-doc-paired-confirm-x64 \
  MPF_DHCPCSVC6_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-dhcpcsvc6-runtime --test live_runtime_oracle \
  -- --ignored --exact native_dhcpcsvc6_matches_wine --test-threads=1 --nocapture
```

Only exactly `MPF_DHCPCSVC6_RUNTIME_LIVE=1` enables either ignored test.
TARGET defaults to `x86_64-pc-windows-gnu`; its only alternative is
`i686-pc-windows-gnu`. Both use private win64/WoW64 prefixes. Baseline-only
replaces the final harness arguments with
`-- --ignored --exact builtin_baseline --test-threads=1 --nocapture` and needs
no BUILD_STD.

## Fresh-native pairing

`native_dhcpcsvc6_matches_wine` runs the complete installed API and policy
baseline, safely archives existing output, and builds via:

```text
cargo run --locked --offline -p xtask -- dhcpcsvc6-dll --target TRIPLE
```

The bounded runner supplies `MPF_CARGO` as a direct installed cargo executable.
`MPF_DHCPCSVC6_RUNTIME_BUILD_STD=1` is mandatory for x86 and adds `--build-std`;
leave it unset for x64. The outputs must be regular, unmarked, bit-set images:

- `target/dhcpcsvc6-runtime/dhcpcsvc6.dll`
- `target/dhcpcsvc6-runtime/i686/dhcpcsvc6.dll`

The focused command still runs **both complete API lanes, controls and both
24-case policy matrices**, not just a smoke test. The recorded run's 18 filtered
tests are test-name selection, not diagnostic suppression. Fresh API traces must equal
the source-derived expectations and builtin traces. Each policy lane is
independently expected from its controlled images; different images' raw
fingerprints need not equal. Both passing paired runs retain `paired-summary.txt`.

See [offline builds](../PORTING.md#offline-build-and-confinement) for standalone
commands and prerequisites. x64 needs installed Windows GNU `core`; x86
build-std uses installed Rust `library/core` and `library/vendor` offline,
subprocess-only `RUSTC_BOOTSTRAP=1` and `-Z build-std=core`, with no downloads or
installed-source/workspace-lockfile edits. Paired x64 rejects BUILD_STD;
paired x86 requires it.

## Full API, entry, unwind and rejection contract

Each lane runs **two identical full probes**. Each probe has initial load plus
two reloads and matches **3058 source-derived stdout lines**:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE: exact absolute module path,
  correct machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code
  entry, prefer-native set, no resource/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is asserted but not printed. Exactly 22 named ordinal code
  exports, no forwarders/entry aliases, missing-name checks and missing ordinals
  0, 23 and 65535.
- Exactly resolved module imports and real loader flags/entry checked before
  manual hooks. Real attach/thread-disable state, repeated-load refcounts,
  joined worker, unload/removal and reload are checked.
- **2880 guarded entry cases**: six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook requires attach-only dispatch, full-width
  instance, low BOOL 1 regardless of backend result, no pointer reads/writes,
  automatic frame/buffer guards and SP preservation. Nonattach preserves last
  error; attach preserves the hook backend's last error.
- **132 stub catches + one local positive control = 133 catches**, using genuine
  caller nested `__try`/`__finally`/`__except`, not VEH/longjmp/ExitProcess success
  adapters. Require exception 80000100, flags 1, two persistent strings
  (`dhcpcsvc6.dll` and exact export name), abnormal finally, both frames' guards,
  restored SP, continuation and continued DLL/OS usability. Retained strings
  are rechecked after stack clobbering, before unload.
- All 22 exports invoked six times by name/ordinal across the lifecycle,
  including **44 retry cases**. RaiseException IAT returns twice with the same
  argument-array/string pointers and genuinely raises on call 3. No invented
  stub signature or resuming a noncontinuable exception; hooks are restored.

Initial totals are catches=89/stubs=88/retry=44/controls=1. Each reload adds 22
catches/stubs. The final stdout row is:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=133 stubs=132 retry=44 controls=1
```

Positive full API probes retain every stderr line: **134 x64** (path + 133 dispatcher lines)
or **267 x86** (module path + 266). x86 preserves both transition/caller
messages. Validate names, order, count, address widths/nonzero PCs, caller and
`kernelbase.dll+OFFSET`. Only the checked module path becomes
`loaded module: <MODULE>` and absolute ASLR PCs become `<PC>`; caller offsets,
messages and order remain exact. CRLF-to-LF is the only other normalization.

Current negative controls require exit 91 and fully validated output for cleared
preference bit, altered entry,
altered first export and corrupted exception-module payload. The missing
explicit native path requires empty stdout and exactly one ordinary-load
failure stderr line (no fallback). An unchanged unmarked installed reference
must reproduce the entire API trace under native-only loading. Builtin
mutations read-only overlay the **actual installed Wine file** after kill
**and** wait: a marked copy alone can redirect to installed bytes. Fresh-native
mutations use its parsed RVAs, not Wine instruction offsets.

## Strict negative-control backport

Historically, altered-control stderr was retained but only exit 91 plus a
failure substring was enforced; stdout was not fully validated. Missing-path
checks enforced exit 91, empty stdout and one prefix-matching failure line,
not exact error 126. Positive API/policy checks were already strict.

Current `validate_rejection` matches the **entire source-derived stdout prefix
and complete stderr**: checked module path, exact final reason/newline and
canonical decimal `u32` last-error (raw value retained, not specified for altered
controls). Payload rejection also checks the positive-control and mutated
`Xhcpcsvc6.dll` dispatcher identities (two x64 / four WoW64 lines), plus the exact
corrupted-payload record. Only the verified path and absolute ASLR PCs are
normalized, plus CRLF to LF; both WoW64 dispatcher lines remain. Missing native
requires exit 91, empty stdout and exactly
`dhcpcsvc6 failure: ordinary LoadLibraryA (last-error=126)\n`—no fallback or extra text.

Retrospective [replay](../../../target/negative-control-backport/dhcpcsvc6/replay-fixed.log)
passed **45 negatives**: altered **20/16**, missing **5/4** (x64/x86);
**25 positives (14/11)** kept identical stdout and old/new normalization.
The [helper log](../../../target/negative-control-backport/dhcpcsvc6/helpers.log)
records **18 passed, 2 live ignored**, including the new adversarial validator test.
Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; [audit report](../../../target/negative-control-backport/validation-report.md),
[machine-readable counts](../../../target/negative-control-backport/validation-summary.json).
This was host replay of retained captures, **not Wine or new native pairing**;
it does not establish a combined host-stage result or reclassify failed runs.
Historical host/live counts below remain unchanged.

## Complete real preference-policy competition

Separate C `--policy ORDER` mode runs **24 cases per lane/architecture**:
builtin bit set/clear × candidate bit set/clear × six load orders.

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

The candidate's own bit does **not** gate selection. The source-positive case
(both bits set, default) must select native; a dedicated helper asserts that
ordinary case independently. All four default bit combinations run live.

The unmarked regular candidate is installed only in the actual private-prefix
`drive_c/windows/system32/dhcpcsvc6.dll` or `syswow64/dhcpcsvc6.dll`.
The probe validates the recognized Windows system directory and loads its
absolute Windows path, avoiding the app-local no-version heuristic. Default
removes WINEDLLOVERRIDES entirely. Explicit orders use `dhcpcsvc6=n`, `n,b`, `b`
or `b,n`; disabled uses `dhcpcsvc6=`. No WINEDLLPATH. Fresh-prefix registry files
are audited for applicable overrides; no host/global registry is changed.

The marked competitor is a controlled target file read-only bound over the
actual installed builtin. Each case is a new process followed by kill **and**
wait before files/overlays change. Prefix installation checks canonical
ancestors and unlinks existing leaf symlinks/hardlinks before create-new;
it never truncates linked installed bytes.

Winner evidence is the mapped builtin marker/classification **and** raw
FNV-1a64 of the mapped 64-byte DOS header, not pathname. Distinct 16-byte tags
`DHCPCSVC6-NATIVE` / `DHCPCSVC6-BUILTN` occupy unused e_res2 bytes [40..56].
The marker at 64, e_lfanew, code/imports/exports remain untouched. Expected
fingerprints are independently computed from controlled files, never masked.
Baseline uses an unmarked installed reference as native stand-in; pairing uses
the fresh builder output. Loaded cases have one exact checked system-path
stderr line; disabled cases have empty stderr. Full 24-row matrices, raw
fingerprints, expectations, registry audits and commands remain in artifacts.

## Confinement, compilation and archival

Mandatory shared `mpf-vga-runtime/tests/data/sandbox.rs` confines every Wine
command, including version/init/cleanup, using bwrap/timeout, private network,
cleared environment, read-only host/source except target, target-local
HOME/XDG/temp/shm, masked `/run`, minimal devices and null stdin. Every session
attempts kill **and** wait even on failure; a failed kill never skips wait.
Compile/build also use shared confinement. Only candidate builds allow nested
user namespaces. No external writes, host installation or background jobs.
Trusted tools/no concurrent hostile repository mutation are assumed.

`data/archive.rs` checks canonical root/target/work/output ancestors and rejects
symlink/nonregular output, work escape and every archive collision **before
rename** to `pre-build-dhcpcsvc6.dll`. All RAII fixtures, including escape
sentinels and sockets, live beneath real repository target. Helpers also cover
policy/default expectations, isolated bit mutation/fingerprints, prefix link
safety, strict diagnostics and the entire independent inventory/count model.
Probe import allowlisting excludes dhcpcsvc6 and all unknown DLLs, including
network backends dhcpcsvc, dhcpsapi, iphlpapi and ws2_32.

C compilation uses Clang `-fms-extensions -std=c11 -O1 -Wall -Wextra -Werror
-Wshadow -Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW GCC.
x64 compiles directly to the GNU target. The inherited x86 workaround uses GNU
preprocessing then MSVC-target compilation, removes only optional `.sxdata`,
and imports `_except_handler3` from msvcrt via dlltool with a target-local
absolute `--temp-prefix`: TMPDIR alone does not move dlltool intermediates out
of a read-only working directory. No SEH registration/scope/unwind code is patched.
The svrapi portability fix is retained: reusable observation result storage is
static and reset each phase, avoiding an unavailable MSVC `_chkstk` dependency
for the enlarged inventory. Actual nested SEH frames, guards and SP checks
remain automatic. **No `_chkstk` failure occurred in this dhcpcsvc6 work.**
Build/probe/init/compile/shutdown bounds are 600/60/100/30/20 seconds plus
three-second kill grace.

## Observed integrated evidence

Logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`dhcpcsvc6-live-x86-integrated.log`](../../../target/phase5-runner/dhcpcsvc6-live-x86-integrated.log) | **19 passed**, 0 failed/ignored/filtered; standalone baseline and complete native pairing |
| [`dhcpcsvc6-live-x64-integrated.log`](../../../target/phase5-runner/dhcpcsvc6-live-x64-integrated.log) | **FAILED: 18 passed, 1 failed**, 0 ignored/filtered; standalone baseline passed |
| [`dhcpcsvc6-live-x64-paired-confirm.log`](../../../target/phase5-runner/dhcpcsvc6-live-x64-paired-confirm.log) | Unchanged complete paired test **1 passed**, 18 test-name-filtered |
| [`dhcpcsvc6-host-integrated.log`](../../../target/phase5-runner/dhcpcsvc6-host-integrated.log) | **322 passed**: 3 runtime unit + 17 oracle helpers + 298 xtask unit + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`dhcpcsvc6-model-contract.log`](../../../target/phase5-runner/dhcpcsvc6-model-contract.log) | Portable library **6 passed**, not native proof |
| [`dhcpcsvc6-clippy-integrated.log`](../../../target/phase5-runner/dhcpcsvc6-clippy-integrated.log) | xtask/runtime/model Clippy passed |

The 298 xtask passes include **14 dhcpcsvc6 builder tests**. Verified artifacts
beneath `target/dhcpcsvc6-runtime-live-oracle/`:

| Run | Directory |
| --- | --- |
| Passing x64 focused pairing | `paired-5-1797512067087250300/` |
| Passing x86 integrated pairing | `paired-12-1797511747669257178/` |
| Passing integrated x64 standalone baseline | `baseline-5-1797511709494883415/` |
| Passing integrated x86 standalone baseline | `baseline-12-1797511711043922143/` |
| Failed integrated x64 paired attempt | `paired-5-1797511743071302463/` |

Both passing paired runs retain a fresh candidate, successful build status and
`paired-summary.txt`. Each `builtin/` and `native/` lane has **two exact
3058-line stdout traces**, plus **134 x64 / 267 WoW64 raw and normalized stderr
lines per probe**. Repetitions and builtin/native normalized traces match. All
five rejection controls (cleared preference bit, entry, export, payload and
missing native) exit 91 in each lane; the builtin lane's unchanged unmarked
reference exits 0. `policy-reference/` and `policy-native/` each match all 24
independently expected rows. No path, diagnostic or fingerprint failure is
filtered away.

### Earlier first-attempt baselines

The following standalone logs remain under `target/phase5-runner/`; both live
baselines passed **1 test, 18 test-name-filtered**, on the first attempt:

| Log | Observed result |
| --- | --- |
| `dhcpcsvc6-installed-x64-pe.log`, `dhcpcsvc6-installed-x86-pe.log` | Exact 22 exports, source-positive bit and two imports audited |
| `dhcpcsvc6-oracle-compile.log` | Standalone rustc `--test -D warnings` passed |
| `dhcpcsvc6-oracle-helpers.log` | 17 passed, two live ignored |
| `dhcpcsvc6-oracle-clippy-direct.log` | Standalone Clippy `--test -D warnings` passed |
| `dhcpcsvc6-oracle-format.log` | Owned Rust formatting passed |
| `dhcpcsvc6-baseline-x64.log` | Full API/controls + 24 policy cases passed first run, 31.64 s |
| `dhcpcsvc6-baseline-x86.log` | Full API/controls + 24 policy cases passed first run, 34.53 s |

Artifact roots under `target/dhcpcsvc6-runtime-live-oracle/`:

- x64: `baseline-2-1797511217452389603/`
- x86: `baseline-2-1797511217944048363/`

Each contains `builtin/`, `policy-reference/`, installed-reference bytes,
expected trace, compiler/import/source-hash logs and full raw process outputs.
Both repetitions had 3058 stdout lines; stderr had 134 x64 / 267 x86 lines.
All four mutations exited 91, missing native exited 91, and unmarked reference
exited 0 with full parity. The cleared-bit diagnostic was exactly
`missing prefer-native DllCharacteristics bit` after its checked path line.

Both architecture policy baselines observed native fingerprint
`e4c1b4c20712791b` and builtin fingerprint `f819aafc83fa1e1a`. These are evidence,
not hardcoded expectations. The source-positive default row was:

```text
policy loaded=1 marker=0 classification=native prefer_native=1 fingerprint=e4c1b4c20712791b loader=1 unload=1 absent=1
```

Retained dispatcher caller offsets were `kernelbase.dll+0004e7dc` (x64) and
`kernelbase.dll+0004b499` (x86). Each earlier baseline recorded six API kill/wait
pairs, all status 0, plus 26 policy pairs: all waits 0, 25 kills 0 and one
accepted final no-server kill 1. No wait was skipped.

These earlier baselines had no initial failure or rerun. That does not describe
the later integrated x64 attempt below.

### Retained integrated failure and confirmation

`dhcpcsvc6-live-x64-integrated.log` remains **FAILED: 18 passed, 1 failed**.
Its standalone baseline passed; `native_dhcpcsvc6_matches_wine` failed strict
stderr in `paired-5-1797511743071302463/policy-reference/case-b1-n1-n`.
The process exited 0 with exact expected stdout:

```text
policy loaded=1 marker=0 classification=native prefer_native=1 fingerprint=e4c1b4c20712791b loader=1 unload=1 absent=1
```

Raw stderr retains the verified path and the unexpected second line:

```text
C:\windows\system32\dhcpcsvc6.dll
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

This happened **before candidate build/native lane**: `build-candidate.status`
is absent. `cleanup=None` reports no cleanup error. The failed log and all raw
artifacts remain retained, never overwritten or diagnostically filtered.

Unchanged focused `dhcpcsvc6-live-x64-paired-confirm.log` passed **1 test**, with
18 test-name-filtered, running both entire API lanes, all controls and both
policy matrices. No relaxed assertion or diagnostic suppression was added.
This is complete passing paired evidence, **not a green x64 aggregate**.

Only documentation was changed for this update; no Wine/build/commit was run.
Native Windows, working DHCPv6 APIs, legacy portable live-oracle success and
workspace-wide validation are not claimed. The portable library's six tests
are separate model evidence; **Phase 5 remains incomplete**.
