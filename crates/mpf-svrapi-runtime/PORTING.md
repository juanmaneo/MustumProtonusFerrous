# Native `svrapi.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/svrapi/{Makefile.in,svrapi.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and `server/mapping.c`.
The [independent oracle](tests/README.md#exact-inventory-and-pinned-hashes)
checks these ten cached source hashes and exact Makefile/spec text.

## Contract ported

This is **Wine-stub compatibility, not working server, access-control, file,
session or share management**. Upstream has no module C sources, resources or
logger. The [runtime](src/lib.rs) and [definitions](svrapi.def) /
[x86 definitions](svrapi-i686.def) expose twenty public, nonforwarded,
unknown-signature executable stubs:

| Ordinal | Export |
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

The pinned shared helper is **`libs/winecrt0/stub.c`**: it loops on imported
`RaiseException(0x80000100, 1, 2, args)`, not `RtlRaiseException`, with no `FIXME`
logger. Its two `ULONG_PTR` payloads point to persistent NUL-terminated
`"svrapi.dll"` and the exact export name. Native stubs retry if RaiseException
returns, preserving argument-array/string pointers and rereading the IAT slot.
They never return or guess x86 argument cleanup. Naked x64 assembly reserves
56 bytes with SEH unwind metadata; x86 uses call/pop-relative module/function/
IAT addressing and only volatile scratch registers.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` once only for reason exactly 1 (process attach),
with the unchanged instance. Its result and the reserved pointer are ignored;
every reason returns exactly TRUE (1). The [portable model](../mpf-svrapi/src/lib.rs)
returns export/exception records, not native ABI/SEH, entry or loader behavior.

## Image and source-clear policy

**Unlike msdelta/xpssvcs, svrapi has no source prefer-native flag.** Its entire
Makefile is `MODULE    = svrapi.dll` plus newline. Installed baselines and fresh
positive candidates require Wine's `DllCharacteristics` bit **0x10** at
`e_lfanew + 0x5e` **clear**; source-derived API stdout says `prefer_native=0`.

An unmarked **ordinary DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable
nonzero entry. The dependency-free `no_std` staticlib has no allocator, TLS,
CRT initialization or logger. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`; OS loader/SEH remain dependencies.

The [builder](../../xtask/src/svrapi_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, excluded implicit exports, no timestamp and no x86
stdcall fixups. It requires exact `DllCharacteristics` **0x160 on x64 / 0x140 on
x86**, not merely a clear prefer-native bit. It validates headers/mappings,
exports/imports, exact retry code, x64 unwind coverage and any nonzero checksum,
then installs the same bytes: **no flag OR, header normalization or checksum
rewrite**. Cargo's archive is staged in a private inode; validated output is
create-new/atomically installed. Pre-existing aliases and builtin/placeholder
markers are rejected. Trusted tools/no hostile concurrent path mutation are
assumed.

The [real 24-case policy matrix](tests/README.md#complete-real-policy-competition)
crosses builtin/candidate bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`,
disabled. These deliberate mutations do not relax the positive image contract.
**Both bits clear + default selects builtin: this is the source-positive case.**
Artificially setting the builtin bit makes default select native; changing the
candidate's bit does not determine the default winner. Explicit orders win;
disabled is `svrapi=`, not a literal `disabled` value. Default removes the
environment override and audits registry overrides. System-directory competition
bypasses the app-local no-version heuristic. Winner proof requires mapped
builtin marker **and** raw DOS-header fingerprint, never pathname alone or
masked fingerprints. Baselines use an unmarked installed reference as the
native stand-in, not fresh Rust runtime proof.

## Offline build and confinement

The package and `svrapi-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 svrapi-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- svrapi-dll
python3 -B target/phase5-runner/run.py 420 svrapi-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- svrapi-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/svrapi-runtime/svrapi.dll` and
`target/svrapi-runtime/i686/svrapi.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing runner supplies
direct installed tools/seeded offline Cargo state, read-only host/source and
no network or automatic installation. Requires Rust with naked assembly,
matching MinGW GCC/import libraries and timeout; x64 needs Windows GNU `core`.
x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement, with no downloads or installed-source/workspace-lockfile edits.
Standalone x86 may omit it with installed core; paired x86 requires
`MPF_SVRAPI_RUNTIME_BUILD_STD=1`, while x64 rejects that flag.

Use only the [integrated sandboxed oracle commands](tests/README.md#running-the-integrated-oracle)
for Wine.
All version/init/probe/cleanup commands are confined with target-only writes
and wineserver **kill AND wait**, including on failure. Builtin mutations bind
altered copies read-only over the actual installed files: copied marked DLLs
alone can redirect to installed bytes. Unmarked-reference and missing explicit
native-path controls prove native loading/no fallback. No host DLL edits or
unsandboxed Wine. The x86 caller-SEH probe uses dlltool's absolute target-local
`--temp-prefix`; TMPDIR alone does not move its intermediates out of a read-only
working directory.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/svrapi/replay-fixed.log)
passed **55 negatives**: altered **28/16**, missing **7/4** (x64/x86), with
**31 positives (20/11) unchanged**. Current [helpers](../../target/negative-control-backport/svrapi/helpers.log):
**18 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Evidence and limits

Inspected integrated logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`svrapi-live-x86-integrated.log`](../../target/phase5-runner/svrapi-live-x86-integrated.log) | **19 passed**, including standalone baseline and complete native pairing |
| [`svrapi-live-x64-integrated.log`](../../target/phase5-runner/svrapi-live-x64-integrated.log) | **FAILED: 18 passed, 1 failed**; standalone baseline passed, paired reference policy rejected extra stderr |
| [`svrapi-live-x64-paired-confirm.log`](../../target/phase5-runner/svrapi-live-x64-paired-confirm.log) | Unchanged complete paired test **1 passed**, 18 test-name-filtered |
| [`svrapi-host-integrated.log`](../../target/phase5-runner/svrapi-host-integrated.log) | **307 passed**: 3 runtime + 17 oracle helpers + 283 xtask unit (including 14 svrapi builder) + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`svrapi-model-contract.log`](../../target/phase5-runner/svrapi-model-contract.log) | Portable library **3 passed**; not native proof |
| [`svrapi-clippy-integrated.log`](../../target/phase5-runner/svrapi-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |

**Both architectures have passing complete fresh-native paired evidence; the
x64 aggregate remains failed, not 19/19.** Verified artifacts beneath
`target/svrapi-runtime-live-oracle/`:

- x64 focused pairing: `paired-5-1797510692747710506/`
- x86 integrated pairing: `paired-8-1797510588181367705/`
- Integrated standalone baselines: x64 `baseline-12-1797510539037867165/`,
  x86 `baseline-8-1797510539044024225/`.

Each passing paired run has `paired-summary.txt`, `builtin/` and `native/`
with two exact **3044-line stdout traces per lane**, **122 x64 / 243 WoW64
stderr lines** per probe including path, and both 24-row policy matrices.
Per probe: 2880 entry cases, 120 stub catches plus one positive SEH control,
and 40 retry cases. Genuine nested caller SEH checks unwinding/continuation;
retry hooks return twice, then genuinely raise on call three without resuming
a raised noncontinuable exception. All positive API-probe stderr is checked before
normalization: only the verified path and absolute ASLR PCs change (plus CRLF to LF); caller
offsets/messages/order and both WoW64 dispatcher lines (16-hex then 8-hex PC
per exception) remain. Altered prefer bit/entry/export/payload and missing-native
controls returned 91 in both lanes; unchanged unmarked builtin reference
returned 0. Both policy matrices match all 24 expected rows, including the
source-clear/default builtin winner. See [integrated evidence and retained
history](tests/README.md#observed-integrated-evidence) for exact artifacts.

### Retained failures and confirmation

- `svrapi-baseline-x86.log` failed linking the independent C probe on undefined
  `_chkstk`, before any Wine command. Artifacts:
  `baseline-2-1797509831055327376/link.stderr` beneath the oracle root above.
  The expanded inventory's 81 retained observations exceeded an x86 stack page.
  Moving **only reusable result storage** off-stack to static storage, reset
  each phase, removed the helper dependency; the final x86 rerun passed. Both
  real nested SEH frames, automatic guards, SP and post-unwind checks remain.
- Initial `svrapi-baseline-x64.log` passed before that probe-storage change;
  it is not substituted for final-source evidence.
- After the change, `svrapi-baseline-x64-rerun.log` failed strict stderr in
  `policy-reference/case-b1-n1-disabled`: an extra `safe_close()` assertion
  appeared despite correct `policy loaded=0 error=126` stdout and process exit 0.
  Artifacts: `baseline-2-1797509915806387937/`. Cleanup completed. The complete
  **unchanged** rerun in `svrapi-baseline-x64-rerun2.log` passed; no diagnostic
  suppression or relaxed checks were added. Failed logs/artifacts remain retained.
- Integrated `svrapi-live-x64-integrated.log` failed in
  `paired-12-1797510583365709493/policy-reference/case-b1-n0-n`: correct native
  winner stdout and exit 0, but the same extra `safe_close()` assertion.
  This was **before candidate build/native lane**; cleanup had no error.
  The unchanged focused confirmation ran both full API lanes and both policy
  matrices successfully. Its 18 filtered tests are test-name selection, not
  diagnostic filtering, and do not erase the failed aggregate.

No Wine or native build was run for this documentation update. Native Windows,
working server APIs, legacy portable live-oracle success, global coverage and
workspace-wide validation are not claimed; **Phase 5 remains incomplete.**
