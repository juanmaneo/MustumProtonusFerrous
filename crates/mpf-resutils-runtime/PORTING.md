# Native `resutils.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/resutils/Makefile.in`](../../target/wine/dlls/resutils/Makefile.in),
[`resutils.spec`](../../target/wine/dlls/resutils/resutils.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c) and
[`stub.c`](../../target/wine/libs/winecrt0/stub.c). Winebuild generates upstream
stub entry points in `tools/winebuild/import.c`.

## Source-defined contract

This is **Wine-stub compatibility, not working cluster, resource-service,
property-management or worker APIs**. Upstream has no module C sources,
resources or logger. The [runtime](src/lib.rs) and
[x64](resutils.def)/[x86](resutils-i686.def) definitions expose **71 named,
unknown-signature raising code stubs**, not data or forwarders. Ordinals
**1–71 follow spec declaration order**; PE name-table sorting must not assign
ordinals. Boundary identities are `ClusWorkerCheckTerminate` (1),
`ResUtilSetUnknownProperties` (63), `ResUtilStartResourceService` (64),
`ResUtilStopResourceService` (65) and `ResUtilVerifyService` (71). The spec is
the complete inventory. **`IMPORTLIB = resutils` requests a build artifact,
not a runtime import or dependency on another resutils implementation.**

The shared stub helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. The two `ULONG_PTR` payloads point to
persistent NUL-terminated `"resutils.dll"` and the exact export name. Native
stubs preserve argument-array/string pointers across retries and reread the
IAT slot if RaiseException returns. Naked x64 assembly reserves 56 bytes with
complete SEH unwind metadata. x86 uses call/pop-relative module/function/IAT
addressing and only volatile scratch registers. Unknown-signature exports
never return; no guessed argument cleanup or signatures are introduced.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns exactly
TRUE (1). Attach leaves the backend's last-error alone; nonattach leaves the
incoming last-error alone. The [portable model](../mpf-resutils/src/lib.rs)
returns records instead of raising. Its constants/payloads do not prove native
ABI, entry, SEH or loader behavior; portable omissions are not native omissions.

## Image, coverage and prefer-native policy

This is an ordinary **unmarked native DLL**, not wmilib driver packaging:
section/file alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit
and executable nonzero entry. The dependency-free `no_std` staticlib has no
allocator, TLS, CRT initialization or logger. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`. OS loading/exception dispatch
remain dependencies; no builtin DLL blob or Wine implementation is linked.

The [builder](../../xtask/src/resutils_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, no implicit exports/timestamp or x86 stdcall
fixups. It validates the **whole fresh bit-clear image before mutation**:
headers/nonoverlapping mappings, exact imports/exports, sorted PE name pointers
mapped to spec-order EAT slots, retry instructions/payloads and any nonzero
checksum. x64 requires **72 complete unwind records**: all 71 naked stubs plus
the nonleaf entry, each exactly once. Coverage uses a count-sized boolean
array, **not a 64-bit mask**. Independent oracle tracking likewise covers all
71 names, including ordinals 63/64/65/71, with bounds, duplicates and guards.
Regressions cover ordinal/name independence with a synthetic unsorted fixture,
nonoverlapping fixture regions, exact retry code and complete unwind coverage.

The Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Only after complete
fresh-link validation does the builder OR Wine's **0x10** `DllCharacteristics`
extension at `e_lfanew + 0x5e`, recompute a present nonzero checksum (leave zero
zero), and validate again. This is independent of builtin marking: no Wine
builtin/placeholder signature is added. Cargo's archive is copied to a private
staging inode; normalized output is create-new/atomically installed. Existing
aliases/markers are rejected; trusted tools and no hostile concurrent path
mutation are assumed.

The [policy oracle](tests/README.md#full-24-case-real-policy-competition) checks
**24 cases per lane**: builtin bit set/clear × candidate bit set/clear ×
`default`, `n`, `n,b`, `b`, `b,n`, disabled. **Default consults the builtin
competitor's bit, not the candidate's.** Both-set/default is the source-positive
native winner; builtin-clear/default selects builtin. Candidate-bit toggles
are negative selection controls. Explicit orders win; disabled is `resutils=`,
not a literal `disabled` value. System-directory competition bypasses the
app-local no-version heuristic. Winner proof checks mapped builtin marker
**and raw DOS-header fingerprint**, not path alone. Both reference/native
matrices passed on both architectures, each observing **10 native / 10 builtin
/ 4 disabled**. Both original bits set/default selected native; builtin-clear
selected builtin regardless of the candidate bit.

## Offline build and confinement

From `/home/neo/dev/mustum`, using the existing bounded target-only runner:

```sh
python3 -B target/phase5-runner/run.py 420 resutils-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- resutils-dll --target x86_64-pc-windows-gnu
python3 -B target/phase5-runner/run.py 420 resutils-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- resutils-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/resutils-runtime/resutils.dll` and
`target/resutils-runtime/i686/resutils.dll`. Standalone packages/lockfiles,
caches, HOME/XDG/temp and staging stay below `target/`. The runner supplies
direct installed tools and seeded offline Cargo state, read-only host/source,
no network and no automatic installation. Requires Rust with naked assembly,
matching MinGW tools/import libraries, bwrap and timeout. x64 uses installed
Windows GNU `core`; x86 `--build-std` uses installed Rust `library/core` and
`library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor replacement. No downloads or installed-source/workspace-lock
edits. Standalone x86 may omit build-std only with matching Windows GNU core
already installed. Paired x86 requires `MPF_RESUTILS_RUNTIME_BUILD_STD=1`;
leave build-std unset for x64, which rejects that opt-in. See
[helper and paired commands](tests/README.md#running-and-native-integration).

Every Wine invocation, including version/init/cleanup, must use the existing
shared sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only
host/source, private network and bounded processes. Cleanup attempts wineserver
**kill AND wait**, including after failure. Recheck disk before large writes;
the oracle fails closed below **4 GiB** free. Preserve raw evidence and reject
unsafe ancestors/archive collisions. Private-prefix installs unlink leaf
aliases before create-new. Builtin mutations read-only overlay controlled
copies on the **actual installed DLL** after kill/wait: a marked target copy
alone may redirect to unchanged installed bytes. No host DLL/registry writes
or unsandboxed Wine. x86 caller-SEH setup uses dlltool's **absolute target-local
`--temp-prefix`**; TMPDIR alone does not keep intermediates out of read-only cwd.

## Observed integrated evidence

Inspected retained logs under `target/phase5-runner/`, without rerunning them:

| Log | Observed result |
| --- | --- |
| [`resutils-live-x64-paired.log`](../../target/phase5-runner/resutils-live-x64-paired.log) | **1 passed**, 23 filtered, 80.24 s; first attempt |
| [`resutils-live-x86-paired.log`](../../target/phase5-runner/resutils-live-x86-paired.log) | **1 passed**, 23 filtered, 87.74 s; first attempt |
| [`resutils-host-integrated.log`](../../target/phase5-runner/resutils-host-integrated.log) | **445 passed**: 3 runtime + 22 oracle helpers + 416 xtask unit (including 16 resutils builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`resutils-model-contract.log`](../../target/phase5-runner/resutils-model-contract.log) | Portable `--lib`: **6 passed**, not native ABI/SEH proof |
| [`resutils-clippy-integrated.log`](../../target/phase5-runner/resutils-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`resutils-review-native-pe.log`](../../target/phase5-runner/resutils-review-native-pe.log) | Independent native PE/source audit passed: all 71 ordinals/payloads/retries, exact imports/preference/checksum, 72 complete x64 unwind records, x86 PIC stubs untouched by relocations |
| [`resutils-review-retained-baselines.log`](../../target/phase5-runner/resutils-review-retained-baselines.log) | **23 passed**, 2 live ignored: 22 helpers plus offline replay of both earlier baselines, complete API/controls/matrices and cleanup |
| [`resutils-review-retained-consumption.log`](../../target/phase5-runner/resutils-review-retained-consumption.log) | Independent source/artifact/mutation/overlay-consumption audit passed; all ten pins, full probes, genuine policy cases and byte fingerprints checked; no Wine |

Paired artifacts under `target/resutils-runtime-live-oracle/`:

- [x64 `paired-5-1797523755020559066/`](../../target/resutils-runtime-live-oracle/paired-5-1797523755020559066/)
- [x86 `paired-12-1797523757969883874/`](../../target/resutils-runtime-live-oracle/paired-12-1797523757969883874/)

Each retains `paired-summary.txt`, successful build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`, with raw/expected output, strict controls and kill/wait
records. Both API lanes match twice against source-derived stdout and complete
normalized diagnostics (counts below), and both 24-case matrices passed. Fresh
candidates match the current standalone outputs byte-for-byte. Retained-evidence
reviews are offline audits, not new live runs. Main ran **only the focused
paired selection**, not a full aggregate live suite; host helpers were tested
separately. Baselines and paired runs had **no live failures, confirmations or
reruns**, and no diagnostics were filtered.

### Earlier standalone evidence

These historical counts/builds remain separate from integrated native proof:

| Log | Observed result |
| --- | --- |
| [`resutils-baseline-x64.log`](../../target/phase5-runner/resutils-baseline-x64.log) | **1 passed**, 23 filtered, 29.31 s; first attempt |
| [`resutils-baseline-x86.log`](../../target/phase5-runner/resutils-baseline-x86.log) | **1 passed**, 23 filtered, 32.08 s; first attempt |
| [`resutils-oracle-helpers.log`](../../target/phase5-runner/resutils-oracle-helpers.log) | **22 passed**, 2 live ignored, 0 failed |
| [`resutils-oracle-compile.log`](../../target/phase5-runner/resutils-oracle-compile.log), [`resutils-oracle-clippy.log`](../../target/phase5-runner/resutils-oracle-clippy.log), [`resutils-oracle-fmt-check.log`](../../target/phase5-runner/resutils-oracle-fmt-check.log) | Standalone direct rustc, strict Clippy and owned-file formatting passed |
| [`resutils-evidence-audit.log`](../../target/phase5-runner/resutils-evidence-audit.log) | Retained source pins/inventory, API/control traces, imports, policy and cleanup audit passed; no new Wine |
| [`resutils-host-agent.log`](../../target/phase5-runner/resutils-host-agent.log) | **16 builder + 3 runtime tests passed**, 25 standalone-harness tests filtered |
| [`resutils-build-x64-agent.log`](../../target/phase5-runner/resutils-build-x64-agent.log), [`resutils-build-x86-agent.log`](../../target/phase5-runner/resutils-build-x86-agent.log) | First and repeated standalone builds passed on both architectures; not Wine proof |
| [`resutils-pe-audit-agent.log`](../../target/phase5-runner/resutils-pe-audit-agent.log), [`resutils-final-agent.log`](../../target/phase5-runner/resutils-final-agent.log) | Exact 71 callable stubs/imports/preference/checksum; 72 x64 unwind records; no x86 base relocations touch PIC stubs |

Artifacts under `target/resutils-runtime-live-oracle/`:

- [x64 `baseline-2-1797523009984887970/`](../../target/resutils-runtime-live-oracle/baseline-2-1797523009984887970/)
- [x86 `baseline-2-1797523044126476336/`](../../target/resutils-runtime-live-oracle/baseline-2-1797523044126476336/)

Each retains pinned source hashes, compiler/import audit, independent expected
trace, `builtin/` raw/normalized probes and controls, `policy-reference/` all
24 cases and cleanup. Both baselines passed first attempt, without live failures,
confirmations or reruns. Two full probes and an unchanged unmarked installed-
reference control each match **3,401 stdout lines**, **428 x64 / 855 WoW64 stderr
lines**: checked path plus 427/854 dispatcher lines. Every full probe checks
**2,880 entry cases, 426 stub catches + 1 positive local SEH control, and 142
retry cases**. Nested caller SEH/guards remain automatic; only observation
storage is static to avoid large x86 frames. Retry hooks return twice, then
genuinely raise; noncontinuable exceptions are never resumed.

Paths are verified before normalization. Only the checked module path and
absolute ASLR PCs are normalized, plus CRLF to LF; caller offsets/messages and
all lines remain. WoW64 retains both dispatcher lines, **16-hex then 8-hex PC**
per exception. No unexpected diagnostic, including `safe_close()`, is filtered.
[Strict complete negative controls](tests/README.md#strict-complete-negative-controls)
require exit 91 and **entire source-derived stdout prefixes and complete stderr**,
not substring rejection. Checks include reasons/newlines, canonical decimal
`u32` last-error (raw value unspecified for altered controls), original/corrupted
payload identities and the exact payload assertion. Missing explicit native
path requires empty stdout and exactly
`resutils failure: ordinary LoadLibraryA (last-error=126)\n`, proving no fallback.

## Native pairing and limits

`native_resutils_matches_wine` completed builtin API/policy, safely archived
old output, built a fresh DLL, then completed native API/policy and compared
full stdout/normalized diagnostics. The unchanged unmarked installed-reference
control remains just a reference control, not a substitute for fresh-runtime
proof. [Reproduction commands](tests/README.md#running-and-native-integration)
select only the paired test, which already includes its own baseline. They use
`MPF_RESUTILS_RUNTIME_LIVE=1`, direct installed `MPF_CARGO`, and for x86
`MPF_RESUTILS_RUNTIME_TARGET=i686-pc-windows-gnu` plus
`MPF_RESUTILS_RUNTIME_BUILD_STD=1`; leave build-std unset for x64.

No Wine, build or Rust tests were run for this documentation update. Working
cluster/resource-service APIs, native Windows, legacy portable live success,
a full aggregate live suite and workspace-wide validation are not claimed.
This proves the pinned source-defined stub/entry/loader contract only;
**Phase 5 remains incomplete**.
