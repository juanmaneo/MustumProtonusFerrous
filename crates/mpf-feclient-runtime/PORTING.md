# Native `feclient.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/feclient/{Makefile.in,feclient.spec}`, shared
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c`,
`dlls/ntdll/loader.c`, `dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and
`server/mapping.c`. The [independent oracle](tests/README.md#exact-50-export-inventory-and-source-pins)
checks these ten cached source hashes and exact Makefile/spec text.

## Source-defined contract

This is **Wine-stub compatibility, not working EFS, encryption, enterprise-data
protection, credentials, file access or other backend functionality**. Upstream
has no module C, resources or logger. The [runtime](src/lib.rs) and
[x64](feclient.def)/[x86](feclient-i686.def) definitions expose **50 named,
unknown-signature raising code stubs**, without forwarders or guessed argument
cleanup. Ordinals **1–50 follow nonalphabetical spec declaration order**, not
the sorted PE name table: `EfsUtilGetCurrentKey` is ordinal 1,
`EdpAllowFileAccessForProcess` is 2 and `OefsCheckSupport` is 50. The
[builder](../../xtask/src/feclient_dll.rs) validates sorted names against those
EAT slots. Ordinal 1 is sorted-name index 45; the independent mutation regression
checks that mapping for PE32/PE32+, with nonoverlapping 50-name fixture regions.
The C probe retains a 64-bit export-presence mask.

The shared helper is **`libs/winecrt0/stub.c`**: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. The two `ULONG_PTR` payloads point to
persistent NUL-terminated `"feclient.dll"` and the exact export name. Native
stubs preserve argument-array/string pointers across retries and reread the
IAT slot if RaiseException returns. Naked x64 assembly reserves 56 bytes with
SEH unwind metadata; x86 uses call/pop-relative module/function/IAT addressing
and only volatile scratch registers. Unknown-signature exports never return.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns exactly
TRUE (1). The [portable model](../mpf-feclient/src/lib.rs) returns exception
records instead of raising. Its modeled constants/payloads are not native ABI,
entry, SEH or loader proof; portable omissions are not native omissions.

## Image and source-correct preference policy

Unlike prefer-native ports, the pinned Makefile contains only
`MODULE    = feclient.dll`. Both installed reference and fresh candidate must
have Wine's **0x10** `DllCharacteristics` extension at `e_lfanew + 0x5e`
**clear**, with positive API stdout `prefer_native=0`. The negative preference
control **sets** that bit; it does not clear it. The builder requires exact
ordinary characteristics **0x160 x64 / 0x140 x86** and rejects bit-set input,
not silently repairs it. It validates any present checksum and installs
**byte-identical** linked output: no prefer-native OR, header/checksum
normalization or builtin stamp.

This is an ordinary **unmarked native DLL**, not wmilib driver packaging:
section/file alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit
and executable nonzero entry. The dependency-free `no_std` staticlib has no
allocator, TLS or CRT initialization. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`; OS loading and exception
dispatch remain dependencies.

The builder links `-shared -nostdlib` with explicit entry/definitions, no
implicit exports or timestamp, and no x86 stdcall fixups. Validation covers
headers/mappings, exact imports/exports, retry instructions/payloads and x64
unwind coverage. Cargo's archive is copied to a private staging inode; validated
output is create-new/atomically installed. Existing aliases and Wine builtin/
placeholder signatures are rejected. Trusted tools and no hostile concurrent
path mutation are assumed.

The [real 24-case policy matrix](tests/README.md#all-24-real-policy-competition-cases)
crosses builtin/candidate bits clear/set with `default`, `n`, `n,b`, `b`, `b,n`
and disabled. **Default consults the builtin's bit, not the candidate's.** Both
original bits clear/default must select **builtin** (the source-positive case).
Setting the builtin bit is a mutation that selects native under default;
candidate-bit toggles are negative selection controls. Explicit orders win;
disabled is `feclient=`, not a literal `disabled` value. Default removes
environment overrides and audits registry overrides. Actual system-directory
competition bypasses the app-local no-version heuristic. Winner proof combines
the mapped builtin marker **and raw DOS fingerprint**, never pathname alone or
masked hashes. Baselines use an unmarked installed reference as native stand-in,
not fresh Rust runtime proof.

## Offline build and confinement

The package and `feclient-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 feclient-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- feclient-dll
python3 -B target/phase5-runner/run.py 420 feclient-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- feclient-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/feclient-runtime/feclient.dll` and
`target/feclient-runtime/i686/feclient.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing bounded runner uses
direct installed tools/seeded offline Cargo state, read-only host/source, no
network and no automatic installation. Requires Rust with naked assembly,
matching MinGW tools/import libraries, bwrap and timeout; x64 needs installed
Windows GNU `core`. x86 `--build-std` uses installed Rust `library/core` and
`library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor replacement. No downloads or edits to installed sources or
the workspace lockfile. Standalone x86 can omit build-std with installed core;
paired x86 requires `MPF_FECLIENT_RUNTIME_BUILD_STD=1`, while x64 rejects it.

Use the [integrated helper and paired commands](tests/README.md#running-and-native-integration)
with distinct evidence labels. Main ran **focused fresh-paired selection**, not
a full aggregate live suite; helpers passed in host validation. Each pairing
includes the complete installed API/policy lane, safely archives prior output,
builds a fresh DLL, then checks the complete native API/policy lane. Both
repetitions must match source expectations and builtin stdout/normalized stderr;
each 24-case matrix has independent image-derived expectations. Only full
success writes `paired-summary.txt`.

Every Wine command, including version/init/cleanup, must use the shared sandbox:
private target-local prefixes/HOME/XDG/temp/shm, read-only host/source, private
network and bounded processes. Cleanup attempts wineserver **kill AND wait**,
even on failure. Builtin mutations read-only overlay controlled copies on the
**actual installed files**; marked copies alone can redirect to installed bytes.
Prefix installation unlinks leaf aliases before create-new; no host DLL/registry
writes or unsandboxed Wine. Missing explicit native-path and unchanged unmarked-
reference controls prove no fallback/genuine native loading. The x86 caller-SEH
probe uses dlltool's **absolute target-local `--temp-prefix`**: TMPDIR alone does
not keep intermediates out of a read-only working directory. Reusable observation
storage is static/reset per phase; real nested SEH frames, automatic guards and
SP checks remain intact.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/feclient/replay-fixed.log)
passed **40 negatives**: altered **12/20**, missing **3/5** (x64/x86), with
**21 positives (8/13) unchanged**. Current [helpers](../../target/negative-control-backport/feclient/helpers.log):
**19 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Observed evidence and limits

Logs beneath `target/phase5-runner/` (inspected, not rerun for this documentation):

| Log | Observed result |
| --- | --- |
| [`feclient-live-x64-paired.log`](../../target/phase5-runner/feclient-live-x64-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 61.93 s |
| [`feclient-live-x86-paired.log`](../../target/phase5-runner/feclient-live-x86-paired.log) | **FAILED: 0 passed, 1 failed**, 19 filtered, 51.06 s; native policy rejected extra stderr |
| [`feclient-live-x86-paired-confirm.log`](../../target/phase5-runner/feclient-live-x86-paired-confirm.log) | Unchanged complete pairing **1 passed**, 0 failed/ignored, 19 filtered, 71.25 s |
| [`feclient-host-integrated.log`](../../target/phase5-runner/feclient-host-integrated.log) | **373 passed**: 3 runtime + 18 oracle helpers + 348 xtask unit (including 16 feclient builder) + 4 CLI; two live ignored, one xtask test filtered |
| [`feclient-model-contract.log`](../../target/phase5-runner/feclient-model-contract.log) | Portable `--lib` **6 passed**; not native proof |
| [`feclient-clippy-integrated.log`](../../target/phase5-runner/feclient-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |
| [`phase5-seven-runtime-host-regression.log`](../../target/phase5-runner/phase5-seven-runtime-host-regression.log) | Seven runtimes + xtask host regression **491 passed**: 21 runtime + 118 helpers + 348 xtask unit + 4 CLI; 14 live ignored, one xtask test filtered |
| [`feclient-oracle-contract.log`](../../target/phase5-runner/feclient-oracle-contract.log) | Ten hashes, independent literal inventories, clear-bit contract and 64-bit export mask match |

**Both architectures have passing complete paired evidence; no full aggregate
live-suite pass is claimed.** Artifacts beneath `target/feclient-runtime-live-oracle/`:

- Passing x64: `paired-5-1797515207283574976/`
- Passing unchanged x86 confirmation: `paired-5-1797515281855935158/`
- Failed initial x86 pairing: `paired-5-1797515207703322027/`

Each passing run retains `paired-summary.txt`, build exit 0, fresh candidate,
`builtin/`, `native/`, `policy-reference/`, `policy-native/`, source/compiler/
import evidence, expected traces and raw outputs. **Each API lane** has two
full probes with **3254 stdout lines**, **302 x64 / 603 WoW64 raw and normalized
stderr lines per probe**, **2880 entry cases**, **301 catches (300 stubs + one
positive SEH control)** and **100 retries**. Genuine nested caller SEH checks
unwind/continuation. Retry hooks return twice, then really raise on call three;
no raised noncontinuable exception is resumed.

All positive API-probe stderr is validated before normalization: only the verified
module path and absolute ASLR PCs change, plus CRLF to LF. Caller offsets, messages and order
remain exact; WoW64 retains both dispatcher lines, **16-hex then 8-hex PC per
exception**. Set preference/altered entry/export/payload and missing explicit-
native controls exited 91 in both lanes; the builtin lane's unchanged unmarked
reference exited 0 with exact API parity. Repeated and builtin/native normalized
traces match. Both **24-case policy matrices** per architecture independently
matched, including both-clear/default builtin selection. The 19 filtered tests
reflect focused test selection, not diagnostic filtering.

### Retained validation history

- [Earlier standalone baselines](tests/README.md#actual-baseline-evidence) both
  passed first attempt: `feclient-baseline-x64.log` (41.86 s), artifacts
  `baseline-2-1797514714072567289/`; `feclient-baseline-x86.log` (44.20 s),
  artifacts `baseline-2-1797514714689243957/`. Each was 1 passed, 19 filtered;
  neither needed a confirmation rerun.
- Initial x86 **pairing** failed in `policy-native/case-b1-n1-n_b`: exact expected
  native-winner stdout (`marker=0 classification=native prefer_native=1`) and
  probe exit 0, but stderr contained the checked `C:\windows\syswow64\feclient.dll`
  path plus this extra line:

  ```text
  Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
  ```

  Cleanup had no error. Both API lanes and the reference policy matrix had
  passed; the native matrix stopped there. This remains **failed**, with no
  `paired-summary.txt`. The single unchanged focused x86 confirmation passed
  both complete API lanes, controls and both matrices. Its fresh candidate is
  byte-identical to the failed run's; no diagnostic suppression, automatic retry
  or relaxed assertions were used. Raw failure evidence is retained in the
  [oracle history](tests/README.md#retained-x86-pairing-failure).

No Wine or build was run for this documentation update. The unchanged legacy
portable live test requires separate `target/oracle` Wine/probe/prefix fixtures
and was not run here. Working EFS/encryption/backend APIs, native Windows,
workspace-wide validation and global coverage are not claimed; **Phase 5
remains incomplete.**
