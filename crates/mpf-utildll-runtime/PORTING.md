# Native `utildll.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/utildll/{Makefile.in,utildll.spec}`, shared
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c`,
`dlls/ntdll/loader.c`, `dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and
`server/mapping.c`. The [independent oracle](tests/README.md#pinned-source-contract)
checks these ten cached source hashes and exact Makefile/spec text.

## Source-defined contract

This is **Wine-stub compatibility, not a working terminal-service, network,
device, modem or other backend implementation**. Upstream has no module C,
resources or logger. The [runtime](src/lib.rs) and
[x64](utildll.def)/[x86](utildll-i686.def) definitions expose **36 named,
unknown-signature raising code stubs**, without forwarders or guessed argument
cleanup. Ordinals 1–36 follow literal spec declaration order, which **happens
to be alphabetical at this pin**; sorting is not the ordinal-assignment rule.
The [builder](../../xtask/src/utildll_dll.rs) checks sorted PE names against
spec-order EAT slots; regression tests reject renumbering and overlapping
synthetic fixture regions. The independent probe uses a 64-bit export mask.

The shared helper is **`libs/winecrt0/stub.c`**: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. The two `ULONG_PTR` payloads point to
persistent NUL-terminated `"utildll.dll"` and the exact export name. Native
stubs preserve array/string pointers across retries and reread the IAT slot
if RaiseException returns. Naked x64 assembly reserves 56 bytes with SEH unwind
metadata; x86 uses call/pop-relative module/function/IAT addressing and only
volatile scratch registers. Unknown-signature exports never return.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns exactly
TRUE (1). The [portable model](../mpf-utildll/src/lib.rs) is only an export
inventory/constants model, not native ABI, entry, SEH or loader proof.

## Image and prefer-native policy

The Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Positive installed
references and fresh candidates require Wine's **0x10** `DllCharacteristics`
extension at `e_lfanew + 0x5e` set. This does not mark the fresh DLL builtin:
it stays **unmarked native**, without Wine builtin/placeholder signatures.

This is an ordinary DLL, not wmilib driver packaging: section/file alignment
**4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable nonzero
entry. The dependency-free `no_std` staticlib has no allocator, TLS or CRT
initialization. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loading and exception dispatch remain dependencies.

The builder links `-shared -nostdlib` with explicit entry/definitions, no
implicit exports or timestamp, and no x86 stdcall fixups. It validates the
**whole fresh bit-clear link before mutation**: headers/mappings, exact
imports/exports, retry instructions/payloads, x64 unwind and any nonzero
checksum. Only then it ORs bit 0x10, updates a present checksum and fully
validates again. Cargo's archive is copied to a private staging inode;
normalized output is create-new/atomically installed. Existing aliases and
builtin/placeholder markers are rejected. Trusted tools and no hostile
concurrent path mutation are assumed.

The [24-case real policy matrix](tests/README.md#all-24-real-preference-policy-cases)
crosses builtin/candidate bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`
and disabled. **Default consults the builtin's bit, not the candidate's.** Both
bits set/default selects native (the source-positive case); builtin bit clear/
default selects builtin. Candidate-bit toggles are negative selection controls.
Explicit orders win; disabled is `utildll=`, not a literal `disabled` value.
Default removes environment overrides and audits registry overrides. Actual
system-directory competition bypasses the app-local no-version heuristic.
Winner proof combines the mapped builtin marker **and raw DOS fingerprint**,
not pathname alone or masked hashes. Baselines use an unmarked installed
reference as native stand-in, not fresh Rust proof.

## Offline build and confinement

The package and `utildll-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 utildll-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- utildll-dll
python3 -B target/phase5-runner/run.py 420 utildll-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- utildll-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/utildll-runtime/utildll.dll` and
`target/utildll-runtime/i686/utildll.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing bounded runner
uses direct installed tools/seeded offline Cargo state, read-only host/source,
no network and no automatic installation. Requires Rust with naked assembly,
matching MinGW tools/import libraries, bwrap and timeout; x64 needs installed
Windows GNU `core`. x86 `--build-std` uses installed Rust `library/core` and
`library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor replacement. No downloads or edits to installed sources or
the workspace lockfile. Standalone x86 can omit build-std with installed core;
paired x86 requires `MPF_UTILDLL_RUNTIME_BUILD_STD=1`, while x64 rejects it.

Use the [integrated helper and paired commands](tests/README.md#running-and-native-integration)
with distinct evidence labels. Main ran **only the fresh-paired test per
architecture**, not a full aggregate live suite; helpers ran in host validation.
Each paired test includes the full installed API/policy lane, safely archives
prior output, builds a fresh DLL, then checks the full native API/policy lane.
Both repetitions must match source expectations and builtin stdout/normalized
stderr; each 24-case matrix has independent image-derived expectations. Only
full success writes `paired-summary.txt`.

Every Wine command, including version/init/cleanup, must use the shared
sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only host/source,
private network and bounded processes. Cleanup attempts wineserver **kill AND
wait**, even on failure. Builtin mutations read-only overlay controlled copies
on the **actual installed files**; marked copies alone can redirect to installed
bytes. Prefix installation unlinks leaf aliases before create-new; no host
DLL/registry writes or unsandboxed Wine. Missing explicit native-path and
unchanged unmarked-reference controls prove no fallback/genuine native loading.
The x86 caller-SEH probe uses dlltool's **absolute target-local `--temp-prefix`**:
TMPDIR alone does not keep intermediates out of a read-only working directory.
Reusable observations are static/reset per phase; real nested SEH frames,
automatic guards and SP checks remain intact.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/utildll/replay-fixed.log)
passed **30 negatives**: altered **12/12**, missing **3/3** (x64/x86), with
**16 positives (8/8) unchanged**. Current [helpers](../../target/negative-control-backport/utildll/helpers.log):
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
| [`utildll-live-x64-paired.log`](../../target/phase5-runner/utildll-live-x64-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 78.77 s |
| [`utildll-live-x86-paired.log`](../../target/phase5-runner/utildll-live-x86-paired.log) | First attempt **1 passed**, 0 failed/ignored, 19 test-name-filtered, 86.76 s |
| [`utildll-host-integrated.log`](../../target/phase5-runner/utildll-host-integrated.log) | **356 passed**: 3 runtime + 18 oracle helpers + 331 xtask unit (including 16 utildll builder) + 4 CLI; two live ignored, one xtask test filtered |
| [`utildll-model-contract.log`](../../target/phase5-runner/utildll-model-contract.log) | Portable library **1 passed**; not native proof |
| [`utildll-clippy-integrated.log`](../../target/phase5-runner/utildll-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |
| [`utildll-oracle-contract.log`](../../target/phase5-runner/utildll-oracle-contract.log) | Ten hashes, independent Rust/C/spec inventories and 64-bit export mask match |

**Both architectures have complete paired proof; no full aggregate live-suite
pass is claimed.** Artifacts beneath `target/utildll-runtime-live-oracle/`:

- x64: `paired-12-1797514179654340582/`
- x86: `paired-8-1797514179654358105/`

Each retains `paired-summary.txt`, successful build status, fresh candidate,
`builtin/`, `native/`, `policy-reference/`, `policy-native/`, source/compiler/
import evidence, expected traces and raw outputs. **Each API lane** has two full
probes with **3156 stdout lines**, **218 x64 / 435 WoW64 stderr lines per probe**,
**2880 entry cases**, **217 catches (216 stubs + one positive SEH control)** and
**72 retries**. Genuine nested caller SEH checks unwind/continuation. Retry
hooks return twice, then really raise on call three; no raised noncontinuable
exception is resumed.

All positive API-probe stderr is validated before normalization: only the
verified module path and absolute ASLR PCs change, plus CRLF to LF. Caller offsets, messages and
order remain exact; WoW64 retains both dispatcher lines, **16-hex then 8-hex PC
per exception**. Cleared preference/altered entry/export/payload and missing
explicit-native controls all exited 91 in both lanes; the builtin lane's
unchanged unmarked reference exited 0 with exact API parity. Repeated and
builtin/native normalized traces match. Both **24-case policy matrices** per
architecture independently matched, including the positive default native
winner. Neither pairing failed or needed a rerun; no diagnostics were suppressed
or assertions relaxed. The 19 filtered tests reflect focused test selection.

[Earlier first-attempt baselines and checks](tests/README.md#actual-baseline-evidence)
remain recorded: `utildll-baseline-x64.log` / `utildll-baseline-x86.log`, with
`baseline-2-1797513614624473493/` / `baseline-2-1797513615233770222/` artifacts.
There are no utildll validation failures or confirmation reruns to report.

No Wine or build was run for this documentation update. Working utility/backend
APIs, native Windows, legacy portable live-oracle success, workspace-wide
validation and global coverage are not claimed; **Phase 5 remains incomplete.**
