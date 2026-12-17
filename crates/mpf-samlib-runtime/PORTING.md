# Native `samlib.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/samlib/Makefile.in`](../../target/wine/dlls/samlib/Makefile.in),
[`samlib.spec`](../../target/wine/dlls/samlib/samlib.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c) and
[`stub.c`](../../target/wine/libs/winecrt0/stub.c), with
`tools/winebuild/import.c` generating the upstream stub entry points.

## Source-defined contract

This is **Wine-stub compatibility, not a working SAM database, account/group,
password, security, RPC or memory-management backend**. Upstream has no module
C sources, resources or logger. The [runtime](src/lib.rs) and
[x64](samlib.def)/[x86](samlib-i686.def) definitions expose **65 named,
unknown-signature raising code stubs**, without forwarders or guessed argument
cleanup. Ordinals **1–65 follow nonalphabetical spec declaration order**, not
sorted PE name order. In particular, `SamChangePasswordUser2`,
`SamChangePasswordUser3`, `SamChangePasswordUser` are ordinals **4, 5, 6**;
`SamiChangePasswordUser2`, `SamiChangePasswordUser3`, `SamiChangePasswordUser`
are **56, 57, 58**. `SamiSetDSRMPasswordOWF` is ordinal **65**. The spec and
architecture definitions above contain the full inventory.

The shared helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. Its two `ULONG_PTR` payloads point to
persistent NUL-terminated `"samlib.dll"` and the exact export name. Native stubs
preserve argument-array/string pointers across retries and reread the IAT slot
if RaiseException returns. Naked x64 assembly reserves 56 bytes with SEH unwind
metadata; x86 uses call/pop-relative module/function/IAT addressing and only
volatile scratch registers. Unknown-signature exports never return.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns exactly
TRUE (1). The [portable model](../mpf-samlib/src/lib.rs) returns exception records
instead of raising. Its constants and modeled payloads are not native ABI,
entry, SEH or loader proof; portable omissions are not native omissions.

## Image, ordinal coverage and prefer-native policy

This is an ordinary **unmarked native DLL**, not wmilib driver packaging:
section/file alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit
and executable nonzero entry. The dependency-free `no_std` staticlib has no
allocator, TLS, CRT initialization or logger. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`; OS loading/exception dispatch
remain dependencies. No embedded builtin DLL or Wine implementation is linked.

The [builder](../../xtask/src/samlib_dll.rs) links `-shared -nostdlib` with explicit
entry/definitions, no implicit exports or timestamp, and no x86 stdcall fixups.
It validates the **whole fresh bit-clear link before mutation**: PE headers and
nonoverlapping mappings, exact imports/exports, sorted name pointers mapped to
spec-order EAT slots, retry instructions/payloads and any nonzero checksum.
On x64 it requires **66 unwind records**: all 65 complete naked stubs plus the
nonleaf default entry, each exactly once. Coverage uses a count-sized boolean
array, **not a 64-bit mask**; ordinal 65 and the entry must not disappear through
truncation or oversized shifts. Regressions cover renumbering, returning stubs,
coverage and nonoverlapping fixture regions on PE32/PE32+.

The Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Only after complete
fresh-link validation does the builder OR Wine's **0x10** `DllCharacteristics`
extension at `e_lfanew + 0x5e`, update a present nonzero checksum (leave zero
zero), and fully validate again. This bit is independent of builtin marking:
no Wine builtin/placeholder signature is added. Cargo's archive is copied to a
private staging inode; normalized output is create-new/atomically installed.
Existing aliases and builtin/placeholder markers are rejected. Trusted tools
and no hostile concurrent path mutation are assumed.

The [policy oracle](tests/README.md#all-24-real-policy-cases-per-lane) passed all
**24 cases in each reference/native lane on both architectures**: both
builtin/candidate bits set/clear × `default`, `n`, `n,b`, `b`, `b,n`, disabled.
**Default consults the builtin competitor's bit, not the candidate's.** Both
original bits set/default selected native; clearing the builtin bit selected
builtin. Candidate-bit toggles are negative selection controls. Explicit orders
win; disabled is `samlib=`, not a literal `disabled` value. Default removes
environment overrides and audits registry overrides. System-directory
competition bypasses the app-local no-version heuristic; winner proof checks
mapped builtin marker **and raw DOS-header fingerprint**, not pathname alone
or masked hashes. Each matrix observed **10 native, 10 builtin, 4 disabled**.

## Offline build and confinement

Workspace/`samlib-dll` CLI integration is exercised by both successful paired
runs below. Build from `/home/neo/dev/mustum` with the existing bounded runner:

```sh
python3 -B target/phase5-runner/run.py 420 samlib-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- samlib-dll
python3 -B target/phase5-runner/run.py 420 samlib-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- samlib-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/samlib-runtime/samlib.dll` and
`target/samlib-runtime/i686/samlib.dll`. Generated standalone packages/lockfiles,
caches, HOME/XDG/temp and staging stay below `target/`. The existing bounded
runner supplies direct installed tools/seeded offline Cargo state, read-only
host/source, no network and no automatic installation. Requires Rust with
naked assembly, matching MinGW tools/import libraries, bwrap and timeout;
x64 needs installed Windows GNU `core`. x86 `--build-std` uses installed Rust
`library/core` and `library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`,
`-Z build-std=core` and installed-vendor replacement. No downloads or edits to
installed sources or the workspace lockfile. Standalone x86 may omit build-std
only when matching Windows GNU core is already installed. Paired x86 requires
`MPF_SAMLIB_RUNTIME_BUILD_STD=1`; leave it unset for x64, which rejects build-std.
See [helper and paired commands](tests/README.md#running-and-native-integration).

Every Wine command, including version/init/cleanup, must use the existing
shared sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only
host/source, private network and bounded processes. Cleanup must attempt
wineserver **kill AND wait**, including on failure. Before large prefix/build/
archive writes, recheck disk space and follow the existing fail-closed **4 GiB**
oracle threshold; do not assume an earlier free-space measurement still holds.
Preserve raw evidence. Archive/prefix setup must reject unsafe ancestors and
collisions; prefix installation unlinks leaf aliases before create-new. Builtin
mutations must read-only overlay controlled copies on the **actual installed
files**: marked copies alone can redirect to installed bytes. No host DLL/
registry writes or unsandboxed Wine. The x86 caller-SEH probe must use dlltool's
**absolute target-local `--temp-prefix`**; TMPDIR alone does not keep its
intermediates out of a read-only working directory.

## Observed paired native proof

The [independent oracle](tests/README.md#apientryseh-expectations) completed the
installed API/policy lane, safely archived old output, built a fresh DLL, then
completed native API/policy and compared both lanes. Both architectures passed
on their **first paired attempt**. Each lane repeats **3,359 source-derived
stdout lines** and **392 x64 / 783 WoW64 stderr lines** twice, checking
**2,880 entry cases, 390 stub catches + 1 positive local SEH control, and 130
retry cases** per probe. All 65 exports use count-sized tracking beyond 64.

- Loader entry/lifecycle and nested caller SEH are real. Retry hooks return
  twice before genuinely raising; raised noncontinuable exceptions are never
  resumed. Only reusable observation storage is static; SEH frames/guards
  remain automatic.
- Paths are checked before normalization. Only the checked module path and
  absolute ASLR PCs vary, plus CRLF to LF; caller offsets/messages/order remain.
  Both WoW64 dispatcher lines remain, 16-hex then 8-hex PC per exception.
- [Strict negative controls](tests/README.md#full-negative-output-controls)
  require exit 91 and the **entire expected stdout prefix and complete stderr**,
  never a failure substring. Checks include exact reasons/newlines, canonical
  decimal `u32` last-error (raw value unspecified for altered controls), both
  payload dispatcher identities and the exact corrupted-payload record. Extra
  or late diagnostics fail; none are suppressed.
- Missing explicit native path requires empty stdout and exactly
  `samlib failure: ordinary LoadLibraryA (last-error=126)\n`, proving no fallback.
  The unchanged unmarked installed-reference control also matches the full
  positive API trace, but is not substituted for fresh-native proof.

## Integrated evidence and limits

Inspected retained logs under `target/phase5-runner/`, without rerunning them:

| Log | Observed result |
| --- | --- |
| [`samlib-live-x64-paired.log`](../../target/phase5-runner/samlib-live-x64-paired.log) | **1 passed**, 22 filtered, 84.05 s; first attempt |
| [`samlib-live-x86-paired.log`](../../target/phase5-runner/samlib-live-x86-paired.log) | **1 passed**, 22 filtered, 92.84 s; first attempt |
| [`samlib-host-integrated.log`](../../target/phase5-runner/samlib-host-integrated.log) | **410 passed**: 3 runtime + 21 oracle helpers + 382 xtask unit (including 16 samlib builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`samlib-model-contract.log`](../../target/phase5-runner/samlib-model-contract.log) | Portable `--lib`: **6 passed**, not native proof |
| [`samlib-clippy-integrated.log`](../../target/phase5-runner/samlib-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`samlib-review-native-pe.log`](../../target/phase5-runner/samlib-review-native-pe.log) | Independent native PE/source audit passed: all 65 ordinals/payloads/retries, exact imports/preference/checksum, 66 x64 unwind records and x86 PIC stubs untouched by relocations |
| [`samlib-review-retained-baselines.log`](../../target/phase5-runner/samlib-review-retained-baselines.log) | **1 passed**, 23 filtered; offline replay of both retained baselines, complete controls/matrices and cleanup, not new Wine execution |

Paired artifacts under `target/samlib-runtime-live-oracle/`:

- [x64 `paired-12-1797521147764177025/`](../../target/samlib-runtime-live-oracle/paired-12-1797521147764177025/)
- [x86 `paired-8-1797521147775310582/`](../../target/samlib-runtime-live-oracle/paired-8-1797521147775310582/)

Each retains `paired-summary.txt`, successful build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`, including raw/expected output, all controls and kill/wait
records. Fresh candidates match the standalone outputs byte-for-byte. Main ran
**only the focused paired selection**, not a full aggregate live suite; helpers
were tested separately on the host. Baselines and paired runs had **no live
failures or reruns**.

[Historical evidence](tests/README.md#historical-standalone-evidence-and-scratch-failures)
retains two scratch-only failures: the first evidence audit incorrectly omitted
allowed UCRT imports; the review replay initially had a broken relative
`include_str!` path. Corrected audit/compile and offline replay passed, without
weakening production checks or rerunning Wine.

Earlier standalone evidence remains separate from integrated/native proof:

| Log | Observed result |
| --- | --- |
| [`samlib-host-agent.log`](../../target/phase5-runner/samlib-host-agent.log) | **16 builder + 3 runtime tests passed**; 25 unrelated standalone-harness tests filtered |
| [`samlib-build-x64-agent.log`](../../target/phase5-runner/samlib-build-x64-agent.log), [`samlib-build-x86-agent.log`](../../target/phase5-runner/samlib-build-x86-agent.log) | First and repeated standalone builds passed on each architecture; not Wine proof |
| [`samlib-final-validation-agent.log`](../../target/phase5-runner/samlib-final-validation-agent.log) | Same 16 + 3 tests passed; all 65 runtime/builder/definition names match spec order; x64 image has 66 unwind records |
| [`samlib-pe-audit-agent.log`](../../target/phase5-runner/samlib-pe-audit-agent.log) | Static PE/disassembly audit: exact 65 callable stubs, two kernel32 imports, no resources, prefer-native/checksum valid; no x86 base relocations touch PIC stubs |

No Wine, build or Rust tests were run for this documentation update. Working
SAM/account/password/backend APIs, native Windows, legacy portable live success,
workspace-wide validation and global coverage are not claimed; **Phase 5 remains
incomplete**.
