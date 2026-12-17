# Native `xpssvcs.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/xpssvcs/{Makefile.in,xpssvcs.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and `server/mapping.c`.
The [independent oracle](tests/README.md) checks these ten cached source
hashes and exact Makefile/spec text, including `-Wb,--prefer-native`.

## Contract ported

This is **Wine-stub compatibility, not XPS processing, packaging or streaming**.
Upstream has no module C sources, resources or logger. The [runtime](src/lib.rs)
and [definitions](xpssvcs.def) expose nine public, nonforwarded,
unknown-signature executable stubs:

| Ordinal | Export |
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

The pinned shared helper is **`libs/winecrt0/stub.c`**: it calls imported
`RaiseException(0x80000100, 1, 2, args)` in a loop, not `RtlRaiseException`,
and emits no `FIXME` tracing. The two `ULONG_PTR` parameters point to persistent
NUL-terminated `"xpssvcs.dll"` and the exact export name. Each native stub
retries if RaiseException returns, preserving argument-array/string pointers
and rereading the IAT slot. It never returns or guesses x86 argument cleanup.
Naked x64 assembly reserves 56 bytes with SEH unwind metadata; x86 uses
call/pop-relative module/function/IAT addresses and volatile scratch registers.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` once only for reason exactly 1 (process attach),
with the unchanged instance. Its result and the reserved pointer are ignored;
every reason returns exactly TRUE (1). The [portable model](../mpf-xpssvcs/src/lib.rs)
describes export/exception records, not entry, native ABI/SEH or loader policy.

## Image and prefer-native semantics

An unmarked **ordinary DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable
nonzero entry. The dependency-free `no_std` staticlib has no allocator, TLS,
CRT initialization or logger; panic falls back to `ud2`, not a stub exception.
Imports are exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`;
OS loader/SEH remain dependencies. Wine dispatcher diagnostics are observable,
not module debug output to discard.

The [builder](../../xtask/src/xpssvcs_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, excluded implicit exports, no timestamp and no
x86 stdcall fixups. It fully validates headers/mappings, exact exports/imports,
retry machine code and x64 unwind coverage before changing the fresh image.
It then ORs only Wine's prefer-native `DllCharacteristics` **0x10** at
`e_lfanew + 0x5e`, updates an existing nonzero PE checksum (leaves zero zero),
and validates the complete contract again. Builtin/placeholder markers and
pre-existing path aliases are rejected; Cargo's archive is staged in a private
inode, and the normalized output is create-new/atomically installed. These
checks assume trusted tools and no hostile concurrent path mutation.

**Default policy consults the builtin competitor's bit, not the native
candidate's bit.** In system-directory competition with both present, builtin
bit set selects native; clear selects builtin. The native bit preserves the
source image contract; toggling it is a negative control, not a selection switch.
The oracle checks 24 cases: both bits set/clear × `default`, `n`, `n,b`, `b`,
`b,n`, disabled. Explicit orders win; disabled means `xpssvcs=`, not a literal
`disabled` value. Default removes the environment override and audits registry
overrides. System-directory loads bypass the app-local no-version heuristic.
Winner proof requires mapped builtin marker **and** raw DOS-header fingerprint,
not pathname alone; see [policy details](tests/README.md#real-prefer-native-competition).

## Offline build and confinement

The package and `xtask` CLI are integrated. From `/home/neo/dev/mustum`, use
the existing target-only offline runner:

```sh
python3 -B target/phase5-runner/run.py 420 xpssvcs-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- xpssvcs-dll
python3 -B target/phase5-runner/run.py 420 xpssvcs-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- xpssvcs-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/xpssvcs-runtime/xpssvcs.dll` and
`target/xpssvcs-runtime/i686/xpssvcs.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing runner supplies
direct installed tools/seeded offline Cargo state, read-only host/source,
no network or automatic installation. Requires Rust with naked assembly,
matching MinGW GCC/import libraries and timeout; x64 needs Windows GNU `core`.
x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement, without downloads or installed-source/workspace-lockfile edits.
Standalone builds may omit it with installed x86 core; paired x86 requires
`MPF_XPSSVCS_RUNTIME_BUILD_STD=1`, while x64 rejects that flag.

Use only the [sandboxed oracle commands](tests/README.md#running-the-integrated-oracle)
for Wine: all init/probe/cleanup commands are confined, with target-only writes
and wineserver **kill AND wait**, including on failure. Mutations bind altered
copies read-only over the actual installed builtin files; no host DLL edits.
The oracle includes native-only missing-path/no-fallback and unmarked-reference
controls. Do not substitute unsandboxed Wine or copied marked-file path checks.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/xpssvcs/replay-fixed.log)
passed **48 negatives**: altered **21/15**, missing **7/5** (x64/x86), with
**33 positives (19/14) unchanged**. Current [helpers](../../target/negative-control-backport/xpssvcs/helpers.log):
**16 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Evidence and limits

**Integrated x64 and x86 baseline + fresh-native paired suites passed.**
Inspected logs under `target/phase5-runner/`:

- `xpssvcs-live-x64-rerun.log` and `xpssvcs-live-x86-integrated.log`: **17 passed
  each**, including installed baseline, fresh-native pairing and 15 helpers;
  no failures, ignored or filtered tests.
- `xpssvcs-host-focused.log`: **275 passed**: 3 runtime unit tests, 15 oracle
  helpers (2 live ignored), 253 xtask unit tests (including 14 xpssvcs builder
  tests; 1 filtered) and 4 CLI tests.
- `xpssvcs-model-contract.log`: portable library target passed (0 tests) and
  **2 export-contract tests passed**; not native proof.
- `xpssvcs-clippy-integrated.log`: xtask/runtime/model all-targets strict Clippy
  (`-D warnings`) passed.
- Earlier `xpssvcs-baseline-x64.log` and `xpssvcs-baseline-x86-rerun.log`:
  installed API + 24-case policy baselines passed.

The [observed artifact paths](tests/README.md#observed-integrated-evidence)
include archived/fresh DLLs, paired summaries, repeated builtin/native traces,
both 24-case policy matrices, mutation controls and bounded cleanup results.

The passing paired artifacts each contain two probes per builtin/native lane:
**2967 stdout lines**, **56 x64 / 111 WoW64 stderr lines** including path,
2880 entry cases, 54 stub catches plus one positive SEH control, and 18 retry
cases per probe. Repeated/paired comparison
retains all diagnostics; only the verified path and absolute ASLR PCs are
normalized (plus CRLF to LF). Caller offsets, messages, ordering and both
WoW64 dispatcher lines remain checked; policy fingerprints are never masked.

Two diagnostic failures remain retained, not filtered away:

- Original `xpssvcs-baseline-x86.log`: policy-reference `case-b1-n0-n` rejected
  an extra `safe_close()` assertion despite correct output/exit 0; the complete
  unchanged baseline rerun passed.
- First `xpssvcs-live-x64-integrated.log`: **16 passed, 1 failed**, in paired
  policy-native `case-b0-n0-b_n`, for the same extra assertion despite correct
  output/exit 0. The full unchanged 17-test rerun passed. Neither failure was
  bypassed with assertion filtering or relaxed diagnostics.

Initial `xpssvcs-host-integrated.log` failed the unchanged portable legacy live
test because `target/oracle/wine-build/dlls/xpssvcs/x86_64-windows/xpssvcs.dll`
was missing. Focused host/model success and the new paired proof do not claim
legacy live success or repair that fixture gap.

No Wine was run for this documentation update. Native Windows execution, XPS
functionality, global coverage and workspace-wide validation are not claimed;
**Phase 5 remains incomplete.**
