# Independent npptools.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness for Wine **11.22**, pinned
at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. Adapted from committed feclient
(`12dcd36`), with expectations from cached spec/winecrt0/loader sources, never
runtime implementation imports or recorded-output expectations.

**Status:** complete fresh-native pairing passed on x86 and on an unchanged x64
confirmation; the initial x64 pairing remains failed for extra reference-policy
stderr. Each selected test includes both full API lanes, controls and both
24-case policy matrices, **not a full aggregate live-suite run**. Integrated
host validation passed **392 tests**, portable `--lib` **7**, and xtask/runtime/
model all-targets strict Clippy passed. Earlier x86 baseline failure and its
contaminated confirmation remain rejected; see [evidence](#actual-evidence-and-retained-failures).

## Source contract and exact export order

`dlls/npptools/Makefile.in` contains:

```make
MODULE    = npptools.dll

EXTRADLLFLAGS = -Wb,--prefer-native
```

Unlike feclient, the installed reference and fresh candidate must have
DllCharacteristics **bit 0x10 at PE + 0x5e SET**. The negative mutation clears
only this bit and must fail. The ordinary source-default policy case, both
original bits set, selects **native**. The candidate's own bit does not control
selection; the builtin's bit gates LO_DEFAULT preference.

There is no module C, resource, TLS or module-specific logger. Exactly two
module imports, both from kernel32: `DisableThreadLibraryCalls` and
`RaiseException`. Default winecrt0 BOOL entry calls the former only for exact
reason 1, ignores its result/reserved pointer, and returns low BOOL 1. No packet
capture, network backend or module implementation is expected.

All **60 exports are unknown-signature raising CODE stubs**, not forwarders or
data. Preserve this literal spec order when assigning ordinals; do not infer it
from name-table order:

| Ordinal | Name |
| --- | --- |
| 1 | ClearEventData |
| 2 | CreateBlob |
| 3 | CreateNPPInterface |
| 4 | DestroyBlob |
| 5 | DestroyNPPBlobTable |
| 6 | DuplicateBlob |
| 7 | FilterNPPBlob |
| 8 | FindOneOf |
| 9 | FindUnknownBlobCategories |
| 10 | FindUnknownBlobTags |
| 11 | GetBoolFromBlob |
| 12 | GetClassIDFromBlob |
| 13 | GetDwordFromBlob |
| 14 | GetMacAddressFromBlob |
| 15 | GetNPPAddressFilterFromBlob |
| 16 | GetNPPBlobFromUI |
| 17 | GetNPPBlobTable |
| 18 | GetNPPEtypeSapFilter |
| 19 | GetNPPMacTypeAsNumber |
| 20 | GetNPPPatternFilterFromBlob |
| 21 | GetNPPTriggerFromBlob |
| 22 | GetNetworkInfoFromBlob |
| 23 | GetStringFromBlob |
| 24 | GetStringsFromBlob |
| 25 | IsRemoteNPP |
| 26 | LockBlob |
| 27 | MarshalBlob |
| 28 | MergeBlob |
| 29 | NmAddUsedEntry |
| 30 | NmHeapAllocate |
| 31 | NmHeapFree |
| 32 | NmHeapReallocate |
| 33 | NmHeapSetMaxSize |
| 34 | NmHeapSize |
| 35 | NmRemoveUsedEntry |
| 36 | RaiseNMEvent |
| 37 | ReadBlobFromFile |
| 38 | RegCreateBlobKey |
| 39 | RegOpenBlobKey |
| 40 | ReleaseEventSystem |
| 41 | RemoveFromBlob |
| 42 | SelectNPPBlobFromTable |
| 43 | SendEvent |
| 44 | SetBoolInBlob |
| 45 | SetClassIDInBlob |
| 46 | SetDwordInBlob |
| 47 | SetMacAddressInBlob |
| 48 | SetNPPAddressFilterInBlob |
| 49 | SetNPPEtypeSapFilter |
| 50 | SetNPPPatternFilterInBlob |
| 51 | SetNPPTriggerInBlob |
| 52 | SetNetworkInfoInBlob |
| 53 | SetStringInBlob |
| 54 | SubkeyExists |
| 55 | UnMarshalBlob |
| 56 | UnlockBlob |
| 57 | WriteBlobToFile |
| 58 | WriteCrackedBlobToFile |
| 59 | recursiveDeleteKey |
| 60 | setKeyAndValue |

C uses `uint64_t` masks and `UINT64_C(1)` shifts, with a compile-time inventory
capacity assertion. PE32/PE32+ mutation fixtures scale to all 60 long names:
name pointers start at 576, ordinal words at 816, strings at 936, and total
image size is computed/rounded from string lengths. Explicit assertions check
non-overlap, section/header bounds and final string bounds. A synthetic
ordinal-two `AardvarkControl` forces ordinal one away from name-table index 0;
regression checks the single `ClearEventData` byte `C -> X`, missing ordinal one
and already-mutated rejection. Real inventory remains unchanged.

All ten cached SHA-256 pins are checked before each live test:

| Cached source under `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/npptools/Makefile.in` | `05e17030c0a0085900efce4b3f8d4040e13290f63448b955fdf36889629d3dfe` |
| `dlls/npptools/npptools.spec` | `5ba3e7fd903b47659d4f5e3216722a2298f33462e3d561abab1340d0c16c0ea2` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |

## Source-derived API/entry/SEH contract

Each lane runs **two identical full probes**, each with initial load and two
reloads, matching **3,324 stdout lines** constructed independently in Rust:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; checked absolute mapped path,
  correct machine, console subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported code
  entry, prefer-native set, no resource/TLS/bound/delay/CLR startup. Supported
  512/4096 alignment is asserted separately, not printed in comparison traces.
- Exactly 60 named ordinal executable exports, no holes/forwarders/entry aliases;
  nine missing names and missing ordinals **0, 61, 65535**. Exactly two resolved
  imports, real loader entry/flags and process-attach/no-thread-call state.
- **2,880 guarded entry cases:** six full-width instances × five reserved
  pointers × eight reasons × four backend BOOLs × three loads. Reversible
  DisableThreadLibraryCalls IAT hook checks attach-only dispatch, exact instance,
  result 1 regardless of backend BOOL, unchanged buffers, automatic guards and
  SP. Nonattach retains incoming last-error; attach retains backend last-error.
- **360 stub catches + one local positive control = 361 catches**, through real
  automatic nested caller `__try`/`__finally`/`__except` frames, with guards in
  both frames, restored SP, abnormal-finally, continuation and post-unwind
  process/DLL usability. Only observation storage is static to avoid i686
  `_chkstk`; the SEH frames and guards are not static. No VEH/longjmp/ExitProcess
  success adapter, invented stub signature or noncontinuable resumption.
- All 60 exports invoked six times by name/ordinal across the lifecycle,
  including **120 retry cases**. RaiseException IAT returns twice, requires the
  identical argument-array/string pointers on every call, then really raises
  on call 3. Require exception `80000100`, flags 1, two persistent strings
  (`npptools.dll`, exact export name), checked again after stack clobbering and
  before unload. Both IAT hooks restored.
- Repeated-load refcounts, joined worker/no-thread-call state, complete unload
  and loader-registration removal, then two reloads.

Initial unwind totals: catches=241/stubs=240/retry=120/controls=1. Each reload
adds 60 catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=361 stubs=360 retry=120 controls=1
```

**Positive full API probes retain every stderr line:** **362 x64** (path + 361
dispatcher lines), **723 x86** (path + 722 transition/caller lines). Validate
names, order, counts,
address widths/nonzero PCs and consistent caller module/offset. Only the
checked path becomes `loaded module: <MODULE>` and absolute ASLR PCs become
`<PC>`; caller offsets/messages/order remain exact. CRLF-to-LF is the only
other normalization. Observed offsets were `kernelbase.dll+0004e7dc` on x64 and
`kernelbase.dll+0004b499` on x86; these remain visible in normalized evidence.
Unexpected `safe_close()` or other extra messages are not filtered.

### Controls, including complete rejection diagnostics

Preference-clear, altered-entry, ordinal-one export-name and corrupted-module-
payload controls must exit 91. The hardened host validates each **complete
stdout prefix and stderr**, not just a matching failure substring. Rejection
last-error remains raw and must be a canonical u32 diagnostic (its prior
success-path value is not specified by LoadLibrary). Payload rejection checks
both exact dispatcher identities, counts/PC format, and the complete payload
failure record. Extra diagnostics before/after the failure are rejected.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| altered preference | 0 | 2 | 2 |
| altered entry | 64 | 2 | 2 |
| altered export | 1 | 2 | 2 |
| altered payload | 1,027 | 5 | 7 |
| missing explicit native path | 0 | 1 | 1 |

Missing-path stderr must be exactly the ordinary-load failure with error 126,
proving no fallback. An unmarked installed copy must independently reproduce
all **3,324 stdout / 362 or 723 stderr** lines under native-only loading. This
is a reference control, **not** fresh-native implementation evidence.

Marked builtin mutation copies are bound read-only over the **actual installed
Wine file** only after wineserver kill **and** wait; a marked target copy alone
could redirect to unchanged installed bytes. Fresh-native mutations use parsed
PE RVAs, never Wine machine-code offsets. Probe import allowlisting permits
only explicit OS/CRT DLLs; helper controls reject npptools, nmapi/NMAPI32,
wpcap, packet, ws2_32, unknown DLLs and duplicate kernel32 imports.

## All 24 real prefer-native competition cases

Separate C `--policy ORDER` mode covers builtin bit set/clear × native bit
set/clear × six orders, **24 cases per lane/architecture**:

| Order | Builtin bit set (source) | Builtin bit clear (mutation) |
| --- | --- | --- |
| default / actual LO_DEFAULT | native | builtin |
| n, n,b | native | native |
| b, b,n | builtin | builtin |
| disabled | fail 126 | fail 126 |

The candidate's own bit is independently observed but does not gate selection.
The ordinary both-set/default case has a dedicated helper and selects native.
Do not weaken the API lane's positive set-bit check to support policy mutations.

Install the regular unmarked native competitor only in the private prefix's
recognized `drive_c/windows/system32/npptools.dll` or `syswow64/npptools.dll`.
The probe validates the Windows system directory and loads that absolute path,
avoiding the app-local no-version heuristic. Default **removes**
WINEDLLOVERRIDES; explicit overrides are `npptools=n`, `npptools=n,b`,
`npptools=b`, `npptools=b,n`; disabled is `npptools=`. No WINEDLLPATH or global
registry changes. Audit fresh prefix registry files for applicable overrides.

Read-only overlay the marked competitor on the actual installed builtin.
Fresh process and kill **and** wait follow every case, including failures,
before either image/overlay is changed. Prefix install checks canonical
ancestors and unlinks leaf symlinks/hardlinks before create-new; it never
truncates linked installed bytes.

Winner proof combines mapped builtin marker/classification with the raw
FNV-1a64 of the mapped 64-byte DOS header, not just a pathname. Distinct 16-byte
tags `MPF-NPPTOOLS-NAT` / `MPF-NPPTOOLS-BLT` occupy unused e_res2 bytes [40..56].
Marker at 64, e_lfanew/code/imports/exports are unchanged. Expected fingerprints
come from controlled input headers without masking. Baseline stand-in images
in both architectures observed native **087c376487bf93a8**, builtin
**6e5e997b5ce43e89**; a fresh candidate may have a different raw fingerprint.
Each completed matrix has 20 loaded cases with exactly one checked system-path
stderr line, and four disabled cases with empty stderr.

## Confinement, compilation, disk limit and archival

Every Wine invocation, including version/init/cleanup, uses unchanged shared
`mpf-vga-runtime/tests/data/sandbox.rs`: bounded timeout/bwrap, cleared private
environment/network, read-only host except target, target-local HOME/XDG/tmp/shm,
masked read-only run, minimal devices, null stdin. Cleanup always attempts
**kill AND wait**, even when execution/logging/validation fails. No background
jobs or writes outside target/scoped tests.

Before either API/policy prefix creation and before candidate archival/build,
strictly parse bounded `df -B1 --output=avail` and refuse large writes below
**4 GiB**. A helper covers threshold/above/below/malformed/overflow reports.
Earlier standalone validation measured about **6.9 GiB** available, above the
cutoff; this is historical, not a current capacity guarantee. Reproduction must
recheck available space rather than assume that measurement still holds.

`data/archive.rs` validates canonical root/target/work/output ancestors before
any rename, rejects symlink/nonregular output, work escapes and all archive
collisions, and preserves bytes as `pre-build-npptools.dll`. All RAII fixtures,
including sockets and escape sentinels, live below real repository target.

C uses Clang `-fms-extensions -std=c11 -O1 -Wall -Wextra -Werror -Wshadow
-Wstrict-prototypes -Wmissing-prototypes`, then matching MinGW GCC with
`-Wl,--fatal-warnings`. x64 uses `--target=x86_64-w64-windows-gnu`. x86 uses
GNU-header preprocessing with `--target=i686-w64-windows-gnu`, then
`--target=i686-pc-windows-msvc` for real caller SEH; objcopy removes only optional
`.sxdata` SafeSEH linker metadata. A tiny dlltool library imports
`msvcrt!_except_handler3`; no unwind tables/registrations are patched. Probe PE
imports are audited after linking. Compiler/linker/source commands and all raw
stdout/stderr/status files remain in each artifact directory.

## Actual evidence and retained failures

Logs are under `target/phase5-runner/`. Artifact directories below are relative
to `target/npptools-runtime-live-oracle/`:

### Integrated paired evidence

| Run log | Observed result | Artifact directory |
| --- | --- | --- |
| [`npptools-live-x86-paired.log`](../../../target/phase5-runner/npptools-live-x86-paired.log) | First attempt **1 passed**, 0 failed/ignored, 21 filtered, 65.83 s | `paired-5-1797518633344658339/` |
| [`npptools-live-x64-paired.log`](../../../target/phase5-runner/npptools-live-x64-paired.log) | **FAILED: 0 passed, 1 failed**, 21 filtered, 21.76 s | `paired-5-1797518632897454821/` |
| [`npptools-live-x64-paired-confirm.log`](../../../target/phase5-runner/npptools-live-x64-paired-confirm.log) | Unchanged complete pairing **1 passed**, 0 failed/ignored, 21 filtered, 55.82 s | `paired-5-1797518712204516124/` |
| [`npptools-host-integrated.log`](../../../target/phase5-runner/npptools-host-integrated.log) | **392 passed**: 3 runtime + 20 oracle helpers + 365 xtask unit (including 16 npptools builder) + 4 CLI; 2 live ignored, 1 xtask filtered | — |
| [`npptools-model-contract.log`](../../../target/phase5-runner/npptools-model-contract.log) | Portable `--lib` **7 passed**; not native proof | — |
| [`npptools-clippy-integrated.log`](../../../target/phase5-runner/npptools-clippy-integrated.log) | xtask/runtime/model all-targets strict Clippy (`-D warnings`) passed | — |

Each successful paired run retains `paired-summary.txt`, build exit 0, fresh
candidate, both API lanes and both policy lanes. **Each API lane** has two full
probes with **3324 stdout / 362 x64 or 723 WoW64 stderr lines per probe** and the
entry/SEH/retry totals above. All four stdout traces and normalized diagnostics
match; all four mutation controls and missing native exit 91 in each lane.
The builtin lane's unchanged unmarked reference exits 0 with full parity.
Both 24-row policy matrices independently match expectations, including the
source-positive both-set/default native winner. The 21 filtered tests reflect
focused test-name selection, not diagnostic filtering; **no full aggregate
live-suite pass is claimed**.

The initial x64 pairing failed in
`paired-5-1797518632897454821/policy-reference/case-b1-n0-n`: exact expected
native-winner stdout (`marker=0 classification=native prefer_native=0`) and
probe exit 0, but stderr retained the checked `C:\windows\system32\npptools.dll`
path plus the same extra `safe_close()` assertion reproduced below. Cleanup
had no error. This was **before candidate build/native lane**; no paired summary
was written. The unchanged focused x64 confirmation passed both full API lanes,
controls and both matrices without suppression or relaxed assertions. That
failure remains failed and is distinct from the earlier x86 history.

### Earlier installed-baseline and strict-control history

| Run log | Result | Artifact directory |
| --- | --- | --- |
| `npptools-baseline-x64.log` | PASS, first attempt, 28.16 s | `baseline-2-1797516211693234957` |
| `npptools-baseline-x86.log` | FAILED, unexpected policy stderr, 29.73 s | `baseline-2-1797516254910148547` |
| `npptools-baseline-x86-confirm-unchanged.log` | Runner returned PASS, **not clean on audit** | `baseline-2-1797516307203923303` |
| `npptools-baseline-x86-strict-controls.log` | PASS, hardened complete diagnostics, 31.27 s | `baseline-2-1797516491684024901` |

The initial x86 failure was policy `case-b0-n1-b.stderr` with an extra line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

One unchanged confirmation completed the policy matrix, but offline audit
found the same extra assertion after the altered-payload failure. The inherited
substring-only negative-control validator had accepted it. This confirmation
is **not claimed as a clean pass**. The new complete rejection validators and
regression test reject it. The hardened x86 run passed without that diagnostic;
no line was removed/suppressed, and all earlier logs remain.

[`npptools-evidence-replay-final.log`](../../../target/phase5-runner/npptools-evidence-replay-final.log)
records read-only replay of all four artifact sets using the hardened
Rust validators, without another Wine run: clean x64 and hardened x86 are
accepted, the initial policy failure and contaminated confirmation are
explicitly retained/rejected. Each successful baseline has API **six** kill/wait
pairs (all 0), policy **26** pairs (all waits 0; kills 25×0 plus final no-server
1). The initial policy failure still has **18** kill/wait pairs, all waits 0.

Other retained logs:

- `npptools-source-hashes.log`, `npptools-installed-x64-pe.log`,
  `npptools-installed-x86-pe.log`: source/installed inventory and positive bit.
- `npptools-oracle-compile-strict-controls.log`,
  `npptools-oracle-clippy-strict-controls.log`,
  `npptools-oracle-helpers-strict-controls.log`: strict compilation/Clippy and
  **20 passed, 2 ignored** helpers. Final compile/Clippy/helper logs use `-final`.
- `npptools-evidence-audit.log`: failed auxiliary Python audit that exposed the
  contaminated confirmation; retained rather than overwritten.
- Target-only replay initially had an Option type-inference compile error in
  `npptools-evidence-replay-compile.log`; explicit `Option<String>` fixed that
  scratch code. Fixed/final compile logs and final replay passed; the latter
  reported **1 passed, 22 filtered**, without rerunning Wine or rehabilitating
  either rejected x86 artifact.

No Wine, native build or legacy portable live test was run for this documentation
update. Native Windows, working packet-capture/NPP/backend APIs, legacy portable
live success and workspace-wide validation are not claimed; **Phase 5 remains
incomplete**.

## Reproduction and native integration

Package/CLI integration is complete. From `/home/neo/dev/mustum`, use the existing
bounded offline runner and distinct labels to preserve all recorded evidence.
The integrated helper-only command runs **20 helpers, 2 live ignored**:

```sh
python3 -B target/phase5-runner/run.py 90 npptools-doc-helpers -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-npptools-runtime --test live_runtime_oracle
```

Direct standalone compilation also remains available (no manifest/lock dependency):

```sh
python3 -B target/phase5-runner/run.py 90 npptools-repro-compile \
  CARGO_MANIFEST_DIR=/home/neo/dev/mustum/crates/mpf-npptools-runtime -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc \
  --edition 2021 --test crates/mpf-npptools-runtime/tests/live_runtime_oracle.rs \
  -D warnings -o target/phase5-runner/npptools-repro-tests
python3 -B target/phase5-runner/run.py 60 npptools-repro-helpers -- \
  target/phase5-runner/npptools-repro-tests
```

Substitute `clippy-driver` for rustc and a distinct output/label for standalone
strict Clippy. `builtin_baseline --ignored --nocapture` is available with
`MPF_NPPTOOLS_RUNTIME_LIVE=1`; add
`MPF_NPPTOOLS_RUNTIME_TARGET=i686-pc-windows-gnu` for x86. Both installed baselines
are already covered above; avoid unnecessary successful repeats.

Main ran **paired-only** selection, not an aggregate include-ignored suite;
each selected test already runs its own complete baseline, controls and both
full 24-case matrices. Reproduce that selection only when storage permits:

```sh
python3 -B target/phase5-runner/run.py 900 npptools-doc-paired-x64 \
  MPF_NPPTOOLS_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-npptools-runtime --test live_runtime_oracle \
  native_npptools_matches_wine -- --ignored --exact --test-threads=1 --nocapture
python3 -B target/phase5-runner/run.py 900 npptools-doc-paired-x86 \
  MPF_NPPTOOLS_RUNTIME_LIVE=1 \
  MPF_NPPTOOLS_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_NPPTOOLS_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-npptools-runtime --test live_runtime_oracle \
  native_npptools_matches_wine -- --ignored --exact --test-threads=1 --nocapture
```

The harness checks/archive-moves old output, then invokes direct installed
`MPF_CARGO` as `cargo run --locked --offline -p xtask -- npptools-dll --target
TRIPLE` (plus `--build-std` for x86). Require a fresh regular **unmarked** DLL at
`target/npptools-runtime/npptools.dll` or
`target/npptools-runtime/i686/npptools.dll`, with prefer-native **set**. Full
paired stdout and narrowly normalized stderr must match exactly. The existing
runner supplies direct cargo and keeps all HOME/cache/build/scratch under
target; never replace the mandatory inner Wine sandbox.
