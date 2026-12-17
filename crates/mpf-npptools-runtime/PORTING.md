# Native `npptools.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/npptools/{Makefile.in,npptools.spec}`, shared
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c`,
`dlls/ntdll/loader.c`, `dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and
`server/mapping.c`. The [independent oracle](tests/README.md#source-contract-and-exact-export-order)
checks these ten cached source hashes and exact Makefile/spec text.

## Source-defined contract

This is **Wine-stub compatibility, not working packet capture, NPP/network
backends, blob/file/registry operations, heap services, events or UI**. Upstream
has no module C, resources or logger. The [runtime](src/lib.rs) and
[x64](npptools.def)/[x86](npptools-i686.def) definitions expose **60 named,
unknown-signature raising code stubs**, without forwarders or guessed argument
cleanup. Ordinals **1–60 follow literal spec declaration order**, which happens
to be alphabetical at this pin; sorting is not the ordinal-assignment rule.
`ClearEventData` is ordinal 1; case-sensitive `recursiveDeleteKey` and
`setKeyAndValue` are 59 and 60. The [builder](../../xtask/src/npptools_dll.rs)
checks sorted PE names against their declared EAT slots. PE32/PE32+ oracle
fixtures scale to all 60 names; a synthetic `AardvarkControl` forces ordinal
one away from name index zero. Regression tests cover ordinal mapping and
nonoverlapping fixture regions. C uses 64-bit export masks with a capacity check.

The shared helper is **`libs/winecrt0/stub.c`**: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. Its two `ULONG_PTR` payloads point to
persistent NUL-terminated `"npptools.dll"` and the exact export name. Native
stubs preserve argument-array/string pointers across retries and reread the IAT
slot if RaiseException returns. Naked x64 assembly reserves 56 bytes with SEH
unwind metadata; x86 uses call/pop-relative module/function/IAT addressing and
only volatile scratch registers. Unknown-signature exports never return.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns exactly
TRUE (1). The [portable model](../mpf-npptools/src/lib.rs) returns exception
records instead of raising. Its modeled constants/payloads are not native ABI,
entry, SEH or loader proof; portable omissions are not native omissions.

## Image and prefer-native policy

The Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Unlike feclient,
both installed reference and fresh candidate require Wine's **0x10**
`DllCharacteristics` extension at `e_lfanew + 0x5e` **set**, with positive API
stdout `prefer_native=1`. This is real Wine loader policy, not a setting with
no runtime effect. It is independent of builtin classification: the fresh DLL
stays **unmarked native**, without Wine builtin/placeholder signatures.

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

The [real 24-case policy matrix](tests/README.md#all-24-real-prefer-native-competition-cases)
crosses builtin/candidate bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`
and disabled. **Default consults the builtin's bit, not the candidate's.** Both
original bits set/default selects native (the source-positive case); builtin
bit clear/default selects builtin. Candidate-bit toggles are negative selection
controls. Explicit orders win; disabled is `npptools=`, not a literal `disabled`
value. Default removes environment overrides and audits registry overrides.
Actual system-directory competition bypasses the app-local no-version heuristic.
Winner proof combines the mapped builtin marker **and raw DOS fingerprint**,
not pathname alone or masked hashes. Baselines use an unmarked installed
reference as native stand-in, not fresh Rust runtime proof.

## Offline build and confinement

The package and `npptools-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 npptools-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- npptools-dll
python3 -B target/phase5-runner/run.py 420 npptools-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- npptools-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/npptools-runtime/npptools.dll` and
`target/npptools-runtime/i686/npptools.dll`. Generated packages/lockfiles,
caches, HOME/XDG/temp and staging stay below `target/`. The existing bounded
runner uses direct installed tools/seeded offline Cargo state, read-only host/
source, no network and no automatic installation. Requires Rust with naked
assembly, matching MinGW tools/import libraries, bwrap and timeout; x64 needs
installed Windows GNU `core`. x86 `--build-std` uses installed Rust
`library/core` and `library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`,
`-Z build-std=core` and installed-vendor replacement. No downloads or edits to
installed sources or the workspace lockfile. Standalone x86 can omit build-std
with installed core; paired x86 requires `MPF_NPPTOOLS_RUNTIME_BUILD_STD=1`,
while x64 rejects it.

Use the [integrated helper and paired commands](tests/README.md#reproduction-and-native-integration)
with distinct evidence labels. Main ran **only the fresh-paired test per
architecture**, not a full aggregate live suite; helpers passed separately in
host validation. Each pairing includes the complete installed API/policy lane,
safely archives prior output, builds a fresh DLL, then checks the complete native
API/policy lane and both 24-case matrices. Only full success writes
`paired-summary.txt`.

Every Wine command, including version/init/cleanup, must use the shared sandbox:
private target-local prefixes/HOME/XDG/temp/shm, read-only host/source, private
network and bounded processes. Cleanup attempts wineserver **kill AND wait**,
even on failure. The oracle fails closed on malformed free-space reports or
less than **4 GiB** available before API/policy prefix creation and candidate
archival/build. Archive and prefix checks reject unsafe ancestors/collisions;
prefix installation unlinks leaf aliases before create-new. Builtin mutations
read-only overlay controlled copies on the **actual installed files**; marked
copies alone can redirect to installed bytes. No host DLL/registry writes or
unsandboxed Wine. The x86 caller-SEH probe uses dlltool's **absolute target-local
`--temp-prefix`**: TMPDIR alone does not keep intermediates out of a read-only
working directory. Static/reset observation storage avoids large x86 frames;
actual nested SEH frames, automatic guards and SP checks remain intact.

## Observed evidence and retained failures

Logs beneath `target/phase5-runner/` (inspected, not rerun for this documentation).
Artifacts below are relative to `target/npptools-runtime-live-oracle/`:

| Log | Observed result / artifact directory |
| --- | --- |
| [`npptools-live-x86-paired.log`](../../target/phase5-runner/npptools-live-x86-paired.log) | First attempt **1 passed**, 0 failed/ignored, 21 test-name-filtered, 65.83 s; `paired-5-1797518633344658339/` |
| [`npptools-live-x64-paired.log`](../../target/phase5-runner/npptools-live-x64-paired.log) | **FAILED: 0 passed, 1 failed**, 21 filtered, 21.76 s; reference policy rejected extra stderr before candidate build; `paired-5-1797518632897454821/` |
| [`npptools-live-x64-paired-confirm.log`](../../target/phase5-runner/npptools-live-x64-paired-confirm.log) | Unchanged complete pairing **1 passed**, 0 failed/ignored, 21 filtered, 55.82 s; `paired-5-1797518712204516124/` |
| [`npptools-host-integrated.log`](../../target/phase5-runner/npptools-host-integrated.log) | **392 passed**: 3 runtime + 20 oracle helpers + 365 xtask unit (including 16 npptools builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`npptools-model-contract.log`](../../target/phase5-runner/npptools-model-contract.log) | Portable `--lib` **7 passed**; not native proof |
| [`npptools-clippy-integrated.log`](../../target/phase5-runner/npptools-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |
| [`npptools-baseline-x64.log`](../../target/phase5-runner/npptools-baseline-x64.log) | First attempt **1 passed**, 20 filtered, 28.16 s; `baseline-2-1797516211693234957/` |
| [`npptools-baseline-x86.log`](../../target/phase5-runner/npptools-baseline-x86.log) | **FAILED: 0 passed, 1 failed**, 20 filtered, 29.73 s; `baseline-2-1797516254910148547/` |
| [`npptools-baseline-x86-confirm-unchanged.log`](../../target/phase5-runner/npptools-baseline-x86-confirm-unchanged.log) | Runner reported **1 passed**, 20 filtered, 33.16 s, but **contaminated/rejected on audit**, not a clean pass; `baseline-2-1797516307203923303/` |
| [`npptools-baseline-x86-strict-controls.log`](../../target/phase5-runner/npptools-baseline-x86-strict-controls.log) | Hardened controls **1 passed**, 21 filtered, 31.27 s; `baseline-2-1797516491684024901/` |
| [`npptools-oracle-helpers-final.log`](../../target/phase5-runner/npptools-oracle-helpers-final.log) | **20 passed**, two live ignored |
| [`npptools-host-agent.log`](../../target/phase5-runner/npptools-host-agent.log) | **16 builder + 3 runtime passed**; 25 unrelated harness tests filtered |
| [`npptools-build-x64-agent.log`](../../target/phase5-runner/npptools-build-x64-agent.log), [`npptools-build-x86-agent.log`](../../target/phase5-runner/npptools-build-x86-agent.log) | Two standalone builds per architecture; not paired proof |
| [`npptools-evidence-replay-final.log`](../../target/phase5-runner/npptools-evidence-replay-final.log) | Read-only replay **1 passed**, 22 filtered; current hardened validators accept clean x64/final x86 and explicitly reject/retain both earlier x86 outcomes |

**Both architectures have passing complete paired evidence; no full aggregate
live-suite pass is claimed.** Each passing pairing retains `paired-summary.txt`,
build exit 0, `fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/`
and `policy-native/`. Each API lane has two full **3324-line stdout traces** and
**362 x64 / 723 WoW64 stderr lines per probe**. Repeated and builtin/native
stdout/normalized stderr match; both matrices have 24 independently expected,
matching rows. The 21 filtered tests reflect focused test selection, not
filtering diagnostics.

Each accepted baseline retains `builtin/`, `policy-reference/`, source/compiler/
import evidence, expected trace and raw outputs. Two repeated main probes plus
one unmarked-reference probe each match **3324 stdout lines**, **362 x64 / 723
WoW64 stderr lines**, **2880 entry cases**, **361 catches (360 stubs + one
positive SEH control)** and **120 retries**. Genuine nested caller SEH checks
unwind/continuation. Retry hooks return twice, then really raise on call three;
no raised noncontinuable exception is resumed. All 24 policy cases match,
including both-set/default native selection.

All positive API-probe stderr is validated before normalization: only the
verified module path and absolute ASLR PCs change, plus CRLF to LF. Caller
offsets, messages and order remain exact; WoW64 retains both dispatcher lines,
**16-hex then 8-hex PC
per exception**. Preference-clear/altered entry/export/payload and missing
explicit-native controls exit 91; the unchanged unmarked reference exits 0
with full parity. [Hardened rejection validation](tests/README.md#controls-including-complete-rejection-diagnostics)
checks **complete stdout prefixes and complete stderr**, not a failure substring.
Payload rejection checks both dispatcher identities and the exact failure
record. Last-error stays raw and must be canonical u32, not a guessed success-
path value. Extra diagnostics before/after any rejection fail; missing native
requires exactly ordinary-load error 126, proving no fallback.

### Retained x64 pairing failure

The initial x64 pairing failed in
`paired-5-1797518632897454821/policy-reference/case-b1-n0-n`: exact expected
native-winner stdout (`marker=0 classification=native prefer_native=0`) and
probe exit 0, but the checked `C:\windows\system32\npptools.dll` path was followed
by the extra `safe_close()` assertion reproduced below. Cleanup had no error.
This was **before candidate build/native lane**; no `paired-summary.txt` exists.
The single unchanged focused x64 confirmation passed both complete API lanes,
controls and both matrices without diagnostic suppression or relaxed checks.
The original failed log and raw artifacts remain failed and retained.

### Retained x86 history

- Initial x86 failed in `policy-reference/case-b0-n1-b`: probe exit 0 but the
  checked `C:\windows\syswow64\npptools.dll` path was followed by:

  ```text
  Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
  ```

- Its unchanged confirmation completed the policy matrix, but the same extra
  assertion followed `builtin/altered-payload`'s expected rejection (exit 91).
  The inherited substring-only validator accepted it. **This is not a clean
  pass.** Full stdout/stderr validation and an extra-line regression now reject
  that retained artifact; the strict-controls x86 run passed without filtering.
- The failed auxiliary Python audit `npptools-evidence-audit.log` exposed this
  contamination. Target-only replay initially failed Option type inference in
  `npptools-evidence-replay-compile.log`; explicit `Option<String>` fixed that
  scratch code. Fixed/final compilation and final replay passed. Replay accepts
  the original clean x64 bytes without another Wine run and does **not**
  rehabilitate either rejected x86 artifact. All earlier logs remain; no lines
  were removed/suppressed. See the [full history](tests/README.md#actual-evidence-and-retained-failures).

No Wine, build or portable live oracle was run for this documentation update.
The unchanged legacy portable live test requires separate `target/oracle`
Wine/probe/prefix fixtures; no success is claimed for it. Working NPP/network/
blob/backend APIs, native Windows, workspace-wide validation and global coverage
are not claimed;
**Phase 5 remains incomplete.**
