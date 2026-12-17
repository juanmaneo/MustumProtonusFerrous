# Native `msdelta.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/msdelta/{Makefile.in,msdelta.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and `server/mapping.c`.
The [independent oracle](tests/README.md#exact-source-contract) checks these ten
cached source hashes and exact Makefile/spec text, including `-Wb,--prefer-native`.

## Contract ported

This is **Wine-stub compatibility, not delta creation, application, compression,
signature generation or allocation**. Upstream has no module C sources,
resources or logger. The [runtime](src/lib.rs) and architecture-specific
[definitions](msdelta.def) / [x86 definitions](msdelta-i686.def) expose fifteen
public, nonforwarded, unknown-signature executable stubs:

| Ordinal | Export |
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

The pinned shared helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: it loops on imported
`RaiseException(0x80000100, 1, 2, args)`, not `RtlRaiseException`, with no `FIXME`
logger. Its two `ULONG_PTR` payloads point to persistent NUL-terminated
`"msdelta.dll"` and the exact export name. Native stubs retry if RaiseException
returns, preserving argument-array/string pointers and rereading the IAT slot.
They never return or guess x86 argument cleanup. Naked x64 assembly reserves
56 bytes with SEH unwind metadata; x86 uses call/pop-relative module/function/
IAT addressing and only volatile scratch registers.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` once only for reason exactly 1 (process attach),
with the unchanged instance. Its result and the reserved pointer are ignored;
every reason returns exactly TRUE (1). The [portable model](../mpf-msdelta/src/lib.rs)
returns export/exception records, not native ABI/SEH, entry or loader behavior.

## Image and prefer-native semantics

An unmarked **ordinary DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable
nonzero entry. The dependency-free `no_std` staticlib has no allocator, TLS,
CRT initialization or logger; panic uses `ud2`, not a stub exception. Imports
are exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`; OS
loader/SEH remain dependencies. Wine dispatcher diagnostics are observable,
not module debug output to discard.

The [builder](../../xtask/src/msdelta_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, excluded implicit exports, no timestamp and no x86
stdcall fixups. It fully validates headers/mappings, exact exports/imports,
retry machine code and x64 unwind coverage **before** changing the fresh link.
It then ORs only Wine's prefer-native `DllCharacteristics` **0x10** at
`e_lfanew + 0x5e`, updates an existing nonzero PE checksum (leaves zero zero),
and fully validates again. Builtin/placeholder markers and pre-existing path
aliases are rejected; Cargo's archive is staged in a private inode, and output
is create-new/atomically installed. Trusted tools and no hostile concurrent
path mutation are assumed.

**Default policy consults the builtin competitor's bit, not the native
candidate's bit.** In system-directory competition, builtin bit set selects
native; clear selects builtin. The candidate bit preserves the source image
contract; toggling it is a negative control, not a selection switch.
The [24-case policy matrix](tests/README.md#real-prefer-native-competition)
crosses both bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`, disabled.
Explicit orders win; disabled means `msdelta=`, not a literal `disabled` value.
Default removes the environment override and audits registry overrides.
System-directory loading bypasses the app-local no-version heuristic. Winner
proof requires mapped builtin marker **and** raw DOS-header fingerprint, not
pathname alone; fingerprints are never normalized. Baselines use an unmarked
installed reference as the native stand-in, not fresh Rust runtime proof.

## Offline build and confinement

The package and `msdelta-dll` CLI are integrated. From `/home/neo/dev/mustum`,
use the existing target-only offline runner:

```sh
python3 -B target/phase5-runner/run.py 420 msdelta-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- msdelta-dll
python3 -B target/phase5-runner/run.py 420 msdelta-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- msdelta-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/msdelta-runtime/msdelta.dll` and
`target/msdelta-runtime/i686/msdelta.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing runner supplies
direct installed tools/seeded offline Cargo state, read-only host/source and
no network or automatic installation. Requires Rust with naked assembly,
matching MinGW GCC/import libraries and timeout; x64 needs Windows GNU `core`.
x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement, with no downloads or installed-source/workspace-lockfile edits.
Standalone x86 may omit it with installed core; paired x86 requires
`MPF_MSDELTA_RUNTIME_BUILD_STD=1`, while x64 rejects that flag.

Use only the [integrated sandboxed oracle commands](tests/README.md#running-the-integrated-oracle)
for Wine.
All version/init/probe/cleanup commands are confined with target-only writes
and wineserver **kill AND wait**, including on failure. Builtin mutations bind
altered copies read-only over the actual installed files; copied marked DLLs
alone can redirect to installed bytes. Unmarked-reference and missing explicit
native-path controls prove native loading/no fallback. No host DLL edits or
unsandboxed Wine. The x86 caller-SEH probe uses dlltool's absolute target-local
`--temp-prefix`: TMPDIR alone does not move its intermediates out of a read-only
working directory.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/msdelta/replay-fixed.log)
passed **48 negatives**: altered **12/24**, missing **4/8** (x64/x86), with
**33 positives (11/22) unchanged**. Current [helpers](../../target/negative-control-backport/msdelta/helpers.log):
**16 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Evidence and limits

**Fresh-native pairing has passed on x64 and x86; no all-green x86 aggregate
is claimed.** Inspected logs under `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| `msdelta-live-x64-integrated.log` | **17 passed**, 0 failed/ignored/filtered: baseline + paired + helpers |
| `msdelta-live-x86-integrated.log` | **FAILED: 16 passed, 1 failed**; standalone baseline failed, complete paired test passed |
| `msdelta-live-x86-rerun.log` | **FAILED: 16 passed, 1 failed**; standalone baseline passed, paired test failed in reference policy |
| `msdelta-live-x86-paired-confirm.log` | **1 passed**, 0 failed, 16 filtered: unchanged complete paired test, both lanes |

The first x86 aggregate rejected an extra `safe_close()` assertion in standalone
baseline `policy-reference/case-b0-n0-n_b`; the aggregate rerun rejected it in
paired `policy-reference/case-b1-n0-n_b`. Both processes had correct stdout and
exit 0. Both failed logs/artifacts remain retained; the unchanged focused
confirmation did not suppress diagnostics or skip the paired test's baseline.
Its 16 filtered tests reflect test-name selection, not stderr filtering. See
[exact failure history and artifact paths](tests/README.md#retained-x86-failures-and-confirmation).

Additional inspected evidence:

- `msdelta-host-integrated.log`: **290 passed**: 3 runtime unit tests, 15 oracle
  helpers (2 live ignored), 268 xtask unit tests (including 14 msdelta builder
  tests; 1 filtered), and 4 CLI tests.
- `msdelta-model-contract.log`: portable **`--lib`: 6 passed**; not native proof
  or legacy portable live-oracle success.
- `msdelta-clippy-integrated.log`: xtask/runtime/model all-targets strict Clippy
  (`-D warnings`) passed.
- Earlier `msdelta-baseline-x64.log` / `msdelta-baseline-x86.log`: **1 baseline
  passed each** (16 filtered), installed API + 24-case policy.

The [passing paired artifacts](tests/README.md#observed-integrated-evidence),
also independently validated by a reviewer, contain two exact **3009-line
stdout traces per builtin/native lane**, **92 x64 / 183 WoW64 stderr lines** per
probe including path, 2880 entry cases, 90 stub catches plus one positive SEH
control, and 30 retry cases. Genuine nested caller SEH checks unwinding/
continuation; retry hooks return twice, then genuinely raise on call three,
without resuming a raised noncontinuable exception. All positive API-probe stderr
is checked before normalization: only the verified path and absolute ASLR PCs change (plus CRLF
to LF); caller offsets/messages/order and both WoW64 dispatcher lines (16-hex
then 8-hex PC per exception) remain. Entry/export/payload/missing-native controls
returned 91; unchanged unmarked reference returned 0. Both reference/native
policy matrices have 24 exact matching rows each. Standalone build success and
unmarked installed-reference loading alone are not fresh-native parity.

No Wine or native build was run for this documentation update. Native Windows
execution, actual delta functionality, legacy portable live-oracle success,
global coverage and workspace-wide validation are not claimed;
**Phase 5 remains incomplete.**
