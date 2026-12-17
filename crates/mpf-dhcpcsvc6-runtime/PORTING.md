# Native `dhcpcsvc6.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/dhcpcsvc6/{Makefile.in,dhcpcsvc6.spec}`, shared
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c`,
`dlls/ntdll/loader.c`, `dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and
`server/mapping.c`. The [independent oracle](tests/README.md#source-contract-and-inventory)
checks these ten cached source hashes and exact Makefile/spec text.

## Contract ported

This is **Wine-stub compatibility, not a DHCPv6 client, lease/prefix manager,
network backend or tracing implementation**. There is no module C source,
resource or logger. The [runtime](src/lib.rs) and
[x64](dhcpcsvc6.def)/[x86](dhcpcsvc6-i686.def) definitions expose all **22
`@ stub` exports**, named executable functions at ordinals 1–22, with no
forwarders or invented signatures. The oracle documents the exact inventory.

The pinned helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. The two `ULONG_PTR` arguments point to
persistent NUL-terminated `"dhcpcsvc6.dll"` and the exact export name. Native
stubs preserve argument-array/string pointers across retries and reread the
RaiseException IAT slot if it returns. Naked x64 assembly reserves 56 bytes
with SEH unwind metadata; x86 uses call/pop-relative module/function/IAT
addressing and only volatile scratch registers. Neither guesses caller
argument cleanup or returns from an unknown-signature stub.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` only for reason exactly 1 (process attach), with
the unchanged instance. It ignores the result and reserved pointer, and always
returns exactly TRUE (1). The [portable model](../mpf-dhcpcsvc6/src/lib.rs)
returns export/exception records; its constants are not native ABI, entry,
SEH or loader proof. Portable omissions are not omissions from this runtime.

## Image and prefer-native policy

The source Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Positive
installed references and native candidates require Wine's **0x10**
`DllCharacteristics` extension at `e_lfanew + 0x5e` **set**, and API stdout
requires `prefer_native=1`. This flag is independent of Wine's builtin marker:
the fresh DLL remains **unmarked native**, not a stamped builtin.

This is an ordinary DLL, not wmilib's driver packaging: section/file alignment
**4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable nonzero
entry. The dependency-free `no_std` staticlib has no allocator, TLS or CRT
initialization. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loader/exception services remain dependencies.

The [builder](../../xtask/src/dhcpcsvc6_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, no implicit exports or timestamp, and no x86
stdcall fixups. It validates the **entire fresh bit-clear link before mutation**:
headers/mappings, imports/exports, exact retry instructions/payloads, x64 unwind
coverage and any nonzero checksum. Only then it ORs bit 0x10, recomputes a
present checksum and fully validates again. No builtin signature is added.
Cargo's archive is copied to a private staging inode; normalized output is
create-new and atomically installed. Existing symlink/hardlink aliases and
builtin/placeholder markers are rejected. Trusted tools and no hostile
concurrent path mutation are assumed.

The [24-case real policy matrix](tests/README.md#complete-real-preference-policy-competition)
crosses builtin/candidate bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`
and disabled. **Default consults the builtin's bit, not the candidate's.** Both
bits set + default is the source-positive native winner; clearing the builtin
bit selects builtin. Toggling only the candidate's bit is a negative control
against treating it as the selection switch. Explicit orders win; disabled is
`dhcpcsvc6=`, not a literal `disabled`. Default removes the environment override
and audits registry overrides. Actual system-directory competition bypasses
the app-local no-version heuristic. Winner proof uses mapped builtin marker
**and raw DOS-header fingerprint**, not pathname alone or masked hashes.
Baselines use an unmarked installed reference as native stand-in, not Rust
runtime proof.

## Offline build and confinement

The package and `dhcpcsvc6-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 dhcpcsvc6-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- dhcpcsvc6-dll
python3 -B target/phase5-runner/run.py 420 dhcpcsvc6-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- dhcpcsvc6-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/dhcpcsvc6-runtime/dhcpcsvc6.dll` and
`target/dhcpcsvc6-runtime/i686/dhcpcsvc6.dll`. Generated packages/lockfiles,
caches, HOME/XDG/temp and staging stay below `target/`. The existing bounded
runner uses direct installed tools/seeded offline Cargo state, read-only
host/source and no network or automatic installation. Requires Rust with naked
assembly, matching MinGW tools/import libraries, bwrap and timeout. x64 needs
installed Windows GNU `core`. x86 `--build-std` uses installed Rust
`library/core` and `library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`,
`-Z build-std=core` and installed-vendor replacement. No downloads or
installed-source/workspace-lockfile edits. Standalone x86 may omit build-std
with installed core; paired x86 requires `MPF_DHCPCSVC6_RUNTIME_BUILD_STD=1`,
while x64 rejects it.

Use the [integrated sandboxed oracle commands](tests/README.md#running-the-integrated-oracle)
for reproduction. The [fresh-native paired test](tests/README.md#fresh-native-pairing)
first runs the full installed API/policy baseline, safely archives old output,
then builds a fresh candidate and runs both API probes, controls and all 24
native policy cases. It requires exact builtin/native stdout and normalized
stderr parity and writes `paired-summary.txt` only on complete success. A
standalone build or baseline is not that proof.

Every Wine command, including version/init/cleanup, must use the shared
sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only host/source,
private network and bounded processes. Cleanup attempts wineserver **kill AND
wait**, even on failure. Builtin mutations read-only overlay altered copies
on the **actual installed files**: a marked copy alone may redirect to installed
bytes. Prefix installs unlink existing leaf aliases before create-new; no host
DLL/registry writes or unsandboxed Wine. Missing explicit native-path and
unchanged unmarked-reference controls prove no fallback and genuine native
loading. The x86 caller-SEH probe uses dlltool's absolute target-local
`--temp-prefix`; TMPDIR alone does not keep its intermediates out of a
read-only working directory. Reusable observation storage is static/reset per
phase; real nested SEH frames, automatic guards and SP checks remain intact.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/dhcpcsvc6/replay-fixed.log)
passed **45 negatives**: altered **20/16**, missing **5/4** (x64/x86), with
**25 positives (14/11) unchanged**. Current [helpers](../../target/negative-control-backport/dhcpcsvc6/helpers.log):
**18 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Observed evidence and limits

Inspected logs beneath `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`dhcpcsvc6-live-x86-integrated.log`](../../target/phase5-runner/dhcpcsvc6-live-x86-integrated.log) | **19 passed**, 0 failed/ignored/filtered; standalone baseline and complete fresh-native pairing |
| [`dhcpcsvc6-live-x64-integrated.log`](../../target/phase5-runner/dhcpcsvc6-live-x64-integrated.log) | **FAILED: 18 passed, 1 failed**, 0 ignored/filtered; standalone baseline passed, paired reference policy rejected extra stderr |
| [`dhcpcsvc6-live-x64-paired-confirm.log`](../../target/phase5-runner/dhcpcsvc6-live-x64-paired-confirm.log) | Unchanged complete paired test **1 passed**, 18 test-name-filtered |
| [`dhcpcsvc6-host-integrated.log`](../../target/phase5-runner/dhcpcsvc6-host-integrated.log) | **322 passed**: 3 runtime + 17 oracle helpers + 298 xtask unit (including 14 dhcpcsvc6 builder) + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`dhcpcsvc6-model-contract.log`](../../target/phase5-runner/dhcpcsvc6-model-contract.log) | Portable library **6 passed**; not native proof |
| [`dhcpcsvc6-clippy-integrated.log`](../../target/phase5-runner/dhcpcsvc6-clippy-integrated.log) | xtask/runtime/model Clippy passed |

**Both architectures have passing complete fresh-native paired evidence; the
x64 aggregate remains failed, not 19/19.** Verified artifacts beneath
`target/dhcpcsvc6-runtime-live-oracle/`:

- x64 focused pairing: `paired-5-1797512067087250300/`
- x86 integrated pairing: `paired-12-1797511747669257178/`
- Integrated standalone baselines: x64 `baseline-5-1797511709494883415/`,
  x86 `baseline-12-1797511711043922143/`.

Each passing paired run has `paired-summary.txt`, `builtin/` and `native/`
with two exact **3058-line stdout traces per lane**, **134 x64 / 267 WoW64 stderr
lines per probe**, including the verified module path. Per probe: **2880 entry
cases, 132 stub catches + one positive SEH control, 44 retry cases**. Genuine
nested caller SEH checks unwinding/continuation; retry hooks return twice, then
really raise on call three, without resuming a raised noncontinuable exception.
All positive API-probe stderr is checked before normalization: only the verified
path and absolute ASLR PCs change (plus CRLF to LF). Caller offsets/messages/order remain exact;
WoW64 retains both dispatcher lines, 16-hex then 8-hex PC per exception.
Cleared prefer bit/altered entry/export/payload and missing-native controls
returned 91 in both lanes; the builtin lane's unchanged unmarked reference
returned 0 with full parity. Both policy matrices match all 24 expected rows,
including the source-positive default native winner.

### Retained baseline and integration history

The earlier standalone `dhcpcsvc6-baseline-x64.log` and
`dhcpcsvc6-baseline-x86.log` each passed first attempt (1 passed, 18 filtered).
Their artifacts remain at `baseline-2-1797511217452389603/` and
`baseline-2-1797511217944048363/`; no initial baseline failure or rerun is implied.

The later integrated x64 paired test failed in
`paired-5-1797511743071302463/policy-reference/case-b1-n1-n`: exact expected
native-winner stdout and exit 0, but an extra
`Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.`
stderr line. Failure was **before candidate build/native lane**; cleanup had no
error. The failed aggregate and raw artifacts are retained. The unchanged
focused confirmation passed both complete API lanes, controls and policy
matrices, without diagnostic suppression or relaxed checks. Its 18 filtered
tests are test-name selection, not stderr filtering, and do not erase the
failed aggregate. See [integrated evidence and retained history](tests/README.md#observed-integrated-evidence).

No Wine or native build was run for this documentation update.
Native Windows, working DHCPv6 APIs, legacy portable live-oracle success,
workspace-wide validation and global coverage are not claimed;
**Phase 5 remains incomplete.**
