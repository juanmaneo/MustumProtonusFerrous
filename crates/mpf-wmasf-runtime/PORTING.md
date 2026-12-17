# Native `wmasf.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/wmasf/{Makefile.in,wmasf.spec}`, shared
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c`,
`dlls/ntdll/loader.c`, `dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and
`server/mapping.c`. The [independent oracle](tests/README.md#exact-source-contract)
checks these ten cached source hashes and exact Makefile/spec text.

## Source-defined contract

This is **Wine-stub compatibility, not working ASF parsing, header/file I/O,
indexing, allocation, codec or media processing**. Upstream has no module C
source, resources or logger. The [runtime](src/lib.rs) and
[x64](wmasf.def)/[x86](wmasf-i686.def) definitions expose all **35 named,
unknown-signature raising code stubs**, without forwarders or guessed argument
cleanup. No actual ASF/media backend is provided.

**Ordinals follow nonalphabetical spec declaration order, 1–35**, not the sorted
PE name table. For example, `ASFCreateLibrary` is ordinal 1,
`CreateAsfCellPoolAllocator` is 8 and `ASFPresTimeToTime` is 28. The
[builder](../../xtask/src/wmasf_dll.rs) validates alphabetical name pointers
against their spec-order EAT ordinal slots; its dedicated regression rejects
alphabetical renumbering. The independent C probe uses a **64-bit export mask**
for all 35 entries. Its altered-export control follows the PE name-ordinal
table to ordinal 1, with a separate PE32/PE32+ regression. See the oracle for
the complete inventory.

The shared stub is **`libs/winecrt0/stub.c`**: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. The two `ULONG_PTR` payloads point to
persistent NUL-terminated `"wmasf.dll"` and the exact export name. Native stubs
preserve the argument-array/string pointers across retries and reread the IAT
slot if RaiseException returns. Naked x64 assembly reserves 56 bytes with SEH
unwind metadata; x86 uses call/pop-relative module/function/IAT addressing and
only volatile scratch registers. Unknown-signature exports never return.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` only for reason exactly 1 (process attach), with
the unchanged instance. It ignores the result and reserved pointer and always
returns exactly TRUE (1). The [portable model](../mpf-wmasf/src/lib.rs) returns
export/exception records; its constants and modeled payloads are not native
ABI, entry, SEH or loader proof. Portable omissions are not native omissions.

## Image and prefer-native policy

The Makefile requests `EXTRADLLFLAGS = -Wb,--prefer-native`. Positive installed
references and fresh candidates require Wine's **0x10** `DllCharacteristics`
extension at `e_lfanew + 0x5e` **set**, with API stdout `prefer_native=1`.
This bit is independent of builtin classification: the fresh DLL stays
**unmarked native**, without Wine builtin/placeholder signatures.

This is an ordinary DLL, not wmilib driver packaging: section/file alignment
**4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable nonzero
entry. The dependency-free `no_std` staticlib has no allocator, TLS or CRT
initialization. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loading and exception dispatch remain dependencies.

The builder links `-shared -nostdlib` with explicit entry/definitions, no
implicit exports or timestamp, and no x86 stdcall fixups. It validates the
**whole fresh bit-clear link before mutation**: headers/mappings, exact
imports/exports, retry instructions/payloads, x64 unwind coverage and any
nonzero checksum. Only then it ORs bit 0x10, recomputes a present checksum and
fully validates again. Cargo's archive is copied to a private staging inode;
normalized output is create-new/atomically installed. Existing path aliases
and builtin/placeholder markers are rejected. Trusted tools and no hostile
concurrent path mutation are assumed.

The [real 24-case policy matrix](tests/README.md#full-real-preference-policy-competition)
crosses builtin/candidate bits set/clear with `default`, `n`, `n,b`, `b`, `b,n`
and disabled. **Default consults the builtin's bit, not the candidate's.** Both
bits set + default is the source-positive native winner; clearing the builtin
bit selects builtin. Candidate-bit toggles control against mistaking that bit
for the selection switch. Explicit orders win; disabled is `wmasf=`, not a
literal `disabled` value. Default removes environment overrides and audits
registry overrides. Actual system-directory competition bypasses the app-local
no-version heuristic. Winner proof combines mapped builtin marker **and raw
DOS-header fingerprint**, never pathname alone or masked hashes. Baselines use
an unmarked installed reference as native stand-in, not Rust runtime proof.

## Offline build and confinement

The package and `wmasf-dll` CLI are integrated. From `/home/neo/dev/mustum`:

```sh
python3 -B target/phase5-runner/run.py 420 wmasf-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- wmasf-dll
python3 -B target/phase5-runner/run.py 420 wmasf-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- wmasf-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/wmasf-runtime/wmasf.dll` and
`target/wmasf-runtime/i686/wmasf.dll`. Generated packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. The existing bounded runner
uses direct installed tools/seeded offline Cargo state, read-only host/source,
no network and no automatic installation. Requires Rust with naked assembly,
matching MinGW tools/import libraries, bwrap and timeout; x64 needs installed
Windows GNU `core`. x86 `--build-std` uses installed Rust `library/core` and
`library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor replacement. No downloads or edits to installed sources or
the workspace lockfile. Standalone x86 can omit build-std with installed core; paired
x86 requires `MPF_WMASF_RUNTIME_BUILD_STD=1`, while x64 rejects it.

Use the [integrated helper and paired commands](tests/README.md#running-and-native-integration)
with distinct evidence labels. Main deliberately ran **only the fresh-paired
test per architecture**, not a full aggregate suite: it already includes the
entire installed API/policy baseline, safely archives prior output, builds a
fresh candidate, then checks the entire native API/policy lane. Both repetitions
must match source expectations and builtin stdout/normalized stderr; both
24-case policy matrices have independent image-derived expectations.
`paired-summary.txt` is written only on full success.

Every Wine command, including version/init/cleanup, must use the shared
sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only host/source,
private network and bounded processes. Cleanup attempts wineserver **kill AND
wait**, even on failure. Builtin mutations read-only overlay controlled copies
on the **actual installed files**; a marked copy alone can redirect to installed
bytes. Prefix installation unlinks existing leaf aliases before create-new;
no host DLL/registry writes or unsandboxed Wine. Missing explicit native-path
and unchanged unmarked-reference controls prove no fallback/genuine native
loading. The x86 caller-SEH probe uses dlltool's absolute target-local
`--temp-prefix`; TMPDIR alone does not keep its intermediates out of a read-only
working directory. Reusable observation storage is static/reset per phase;
real nested SEH frames, automatic guards and SP checks remain intact.

## Strict negative-control backport

Historical altered-control stderr was retained, but only exit 91 plus a failure
substring was enforced; negative stdout was not fully validated. Missing-path
checks required empty stdout and one prefix-matching failure line, not exact
error 126. Positive API/policy diagnostics were already checked strictly.

The [hardened contract](tests/README.md#strict-negative-control-backport) checks
entire expected negative stdout and stderr, canonical decimal `u32` last-error
(value unspecified for altered controls), and exact missing-path failure 126.
Retrospective [replay](../../target/negative-control-backport/wmasf/replay-fixed.log)
passed **40 negatives**: altered **12/20**, missing **3/5** (x64/x86), with
**22 positives (8/14) unchanged**. Current [helpers](../../target/negative-control-backport/wmasf/helpers.log):
**19 passed, 2 live ignored**; historical host/live counts below remain unchanged.

Across seven modules, **240 altered + 66 missing = 306 negatives** passed and
**181 positives** were unchanged; see the [audit report](../../target/negative-control-backport/validation-report.md)
and [counts](../../target/negative-control-backport/validation-summary.json).
This is host replay of retained captures, **not new Wine/native pairing** or a
combined host-stage result. Historical failed runs remain failed.

## Observed evidence and retained failures

Logs beneath `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`wmasf-live-x64-paired.log`](../../target/phase5-runner/wmasf-live-x64-paired.log) | Complete paired test **1 passed**, 0 failed/ignored, 19 test-name-filtered |
| [`wmasf-live-x86-paired.log`](../../target/phase5-runner/wmasf-live-x86-paired.log) | **FAILED: 0 passed, 1 failed**, 19 filtered; reference policy rejected extra stderr before candidate build |
| [`wmasf-live-x86-paired-confirm.log`](../../target/phase5-runner/wmasf-live-x86-paired-confirm.log) | Unchanged complete paired test **1 passed**, 0 failed/ignored, 19 filtered |
| [`wmasf-host-integrated.log`](../../target/phase5-runner/wmasf-host-integrated.log) | **339 passed**: 3 runtime + 18 oracle helpers + 314 xtask unit (including 15 wmasf builder) + 4 CLI; 2 live ignored, 1 xtask filtered |
| [`wmasf-model-contract.log`](../../target/phase5-runner/wmasf-model-contract.log) | Portable library **2 passed**; not native proof |
| [`wmasf-clippy-integrated.log`](../../target/phase5-runner/wmasf-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed |

**Both architectures have passing complete paired evidence; no full aggregate
live-suite pass is claimed.** Verified artifacts beneath
`target/wmasf-runtime-live-oracle/`:

- Passing x64 pairing: `paired-12-1797513035860264689/`
- Passing unchanged x86 pairing: `paired-5-1797513135633800269/`
- Failed initial x86 pairing: `paired-8-1797513035860737472/`

Each passing paired run retains `paired-summary.txt`, successful build status,
and `builtin/` plus `native/` lanes. **Each lane** has two exact **3149-line
stdout traces**, **212 x64 / 423 WoW64 raw and normalized stderr lines per
probe**, including the verified module path. Per probe:
**2880 entry cases, 211 catches (210 stubs + one positive SEH control), 70 retry
cases**. Genuine nested caller SEH checks unwinding/continuation. Retry hooks
return twice, then really raise on call three; no raised noncontinuable
exception is resumed. All positive API-probe stderr is checked before normalization:
only the verified path and absolute ASLR PCs change (plus CRLF to LF). Caller offsets,
messages and order remain exact; WoW64 retains both dispatcher lines, 16-hex
then 8-hex PC per exception. Cleared prefer bit/altered entry/export/payload
and missing-native controls returned 91 in both lanes; the builtin lane's
unchanged unmarked reference returned 0 with full parity. Repeated and
builtin/native normalized traces match. Both policy matrices independently
match all 24 expected rows.

### Retained history

Details and raw diagnostics remain in the [oracle evidence](tests/README.md#actual-evidence-and-retained-failures):

- `wmasf-oracle-compile.log` failed E0308: 34 entries in the 35-element Rust
  inventory; `wmasf-oracle-contract.log` also failed independent inventory
  checking, **before any Wine run**. Missing ordinal 28 `ASFPresTimeToTime` was
  restored, not the expected count reduced. `wmasf-oracle-compile-fixed.log`
  and `wmasf-oracle-contract-fixed.log` record corrected compilation and matching
  35-entry Rust/C/spec inventories, all ten hashes and the 64-bit export mask.
- Earlier standalone `wmasf-baseline-x64.log` passed first attempt (1 passed,
  19 filtered); artifacts: `baseline-2-1797512548684777861/`.
  `wmasf-baseline-x86.log` failed (0 passed, 1 failed, 19 filtered); artifacts:
  `baseline-2-1797512548196911065/`. Its unchanged confirmation
  `wmasf-baseline-x86-confirm.log` passed (1 passed, 19 filtered); artifacts:
  `baseline-2-1797512597422967191/`.
- That initial x86 baseline failed in `policy-reference/case-b1-n1-n_b` despite exact expected
  native-winner stdout and process exit 0. Raw stderr retained the checked
  `C:\windows\syswow64\wmasf.dll` path plus
  `Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.`
  Cleanup had no error. It remains failed; the single unchanged confirmation
  passed without source/binary changes, automatic retry, diagnostic filtering
  or relaxed assertions. That standalone x64 baseline was not rerun.
- The later initial x86 **paired** attempt failed in
  `paired-8-1797513035860737472/policy-reference/case-b0-n1-b_n`: correct
  builtin-winner stdout (`marker=1 classification=builtin prefer_native=0`)
  and exit 0, but the same extra `safe_close()` assertion. This was **before
  candidate build/native lane**; cleanup had no error. The failed test remains
  failed. Its unchanged focused confirmation passed both complete API lanes,
  controls and both policy matrices without suppression or relaxed checks.
  The 19 filtered tests are test-name selection, not diagnostic filtering.
No Wine or native build was run for this documentation update. Native Windows,
working ASF/media APIs, legacy portable live-oracle success, workspace-wide
validation and global coverage are not claimed; **Phase 5 remains incomplete.**
