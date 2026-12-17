# Independent pwrshplugin.dll Wine/native oracle

Independent C caller-SEH probe and Rust harness adapted from committed strmdll
(`aa5ea06`). Wine **11.22**, source pin
**`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`**. Resource expectations are
constructed from pinned Wine sources; no production resource, runtime or builder
is imported, and captured output never becomes the expected model.

**Status:** focused builtin/fresh-native pairs passed on both architectures:
x64 first attempt; x86 unchanged confirmation after the first pair strictly
rejected an extra `safe_close()` diagnostic. **505 integrated host tests and
7 portable model tests passed**; integrated xtask/runtime/model Clippy passed.
Both earlier installed baselines passed first attempt. Each clean pair includes
all controls and **both complete 24-case policy matrices**. Main did **not** run
a full aggregate all-live selection; the failed attempt is retained below.

## Exact source contract

The Makefile is checked literally, including spacing and its custom description:

```make
MODULE    = pwrshplugin.dll

VER_FILEDESCRIPTION_STR = "Wine powershell plugin"
VER_PRODUCTVERSION      = 6,3,9600,16384
```

There is **no --prefer-native**. Positive API/source images require bit **0x10 at
PE + 0x5e CLEAR**. The negative preference mutation **sets** only it. Ordinary
source-default system-directory competition selects **builtin**. Artificial
policy bit-set cases do not weaken the positive API contract.

All twelve exports are named unknown-signature raising **CODE** stubs, in exact
source ordinal order:

| Ordinal | Name |
| --- | --- |
| 1 | `GetCLRVersionForPSVersion` |
| 2 | `PerformWSManPluginReportCompletion` |
| 3 | `WSManPluginCommand` |
| 4 | `WSManPluginConnect` |
| 5 | `WSManPluginReceive` |
| 6 | `WSManPluginReleaseCommandContext` |
| 7 | `WSManPluginReleaseShellContext` |
| 8 | `WSManPluginSend` |
| 9 | `WSManPluginShell` |
| 10 | `WSManPluginShutdown` |
| 11 | `WSManPluginSignal` |
| 12 | `WSManPluginStartup` |

In particular ordinal 1 is invoked and caught as a raising stub, not called as a
CLR/version service. No module C/logger/CLR startup/PowerShell backend. Exactly
two kernel32 imports: `DisableThreadLibraryCalls` and `RaiseException`. Default
winecrt0 BOOL entry calls Disable only for exact process-attach reason 1, passes
the full-width instance, ignores the backend result/reserved pointer, returns low
BOOL 1, and preserves backend/incoming last-error as appropriate.

### All 15 checked SHA-256 pins

Each live setup checks every cached source before executing Wine:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/pwrshplugin/Makefile.in` | `0c9c1d6854471ec432a4981946704dd4828c0522aea7370b1df466e0de28cd71` |
| `dlls/pwrshplugin/pwrshplugin.spec` | `86d74562aa8b251dc896c855bb68a8eaaec517f6511d884c4cabf9ec32a57b76` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |
| `include/common.ver` | `912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0` |
| `include/ntverp.h.in` | `a074483cfd35210216b27a4c61f25836687155e5a697d4dca68e6c42c74fe0c0` |
| `include/verrsrc.h` | `9f65715106cf02a4635a900be64971e1b442e91b1597132701f29d12038fbe0b` |
| `tools/makedep.c` | `40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50` |
| `tools/wrc/genres.c` | `cd347870e341ebdd27a8142b4e21fd91e83ed85f59c1532df3d9b283c12c4666` |

## Independently constructed exact version resource

`data/resources.rs` constructs the complete expected resource from common.ver,
ntverp/verrsrc definitions, the Makefile's explicit description/version and
makedep/WRC generation rules. It does not read the production `.rc`, builder,
runtime library or installed bytes to construct expectations.

Exactly **RT_VERSION (16) / id 1 / language 0**, **928 bytes**, with no other
resource leaves. Neutral resource language is distinct from version table
**040904B0** and translation **0409/04B0**.

- File/product version: **6.3.9600.16384**; fixed MS `0x00060003`, LS `0x25804000`.
- Company: `Microsoft Corporation`.
- Description: `Wine powershell plugin` (not the module basename).
- Internal/original filename: `pwrshplugin.dll`.
- Product: `Wine 11.22`.
- Copyright: `Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)`.
- Source-derived WRC container lengths: **768** at offset 92 (`StringFileInfo`),
  **732** at offset 128 (string table). Trailing DWORD alignment is included;
  final table padding is checked at bytes 858–859.
- All 13 fixed DWORDs, strings/terminators, schema and padding bytes are compared
  exactly. No build/version metadata is masked.
- Independently constructed payload SHA-256:
  `6d8f34c01592c1e6011d1f2ef2ba0fa2284cd089066b44329dae7472e36c0734`.
  This recorded hash documents evidence; it does not replace full-byte checks.

Host static checks walk the complete resource tree, exact leaf size/codepage/
reserved fields and full payload. PE32/PE32+ helpers reject malformed trees,
extents, metadata and **every individual payload-byte mutation**.

`data/resources.h` audits all leaves through A/W Find/FindEx/Enum/Size/Load/Lock/
obsolete FreeResource APIs. Guarded VerQueryValueW checks fixed fields,
translation and all eight strings, including exact query lengths, in-buffer
pointers and no buffer/guard writes. The OS `version.dll` query provider is loaded
dynamically; no CLR or PowerShell implementation supplies oracle behavior.

Each full API probe checks the resource at initial/reload1/reload2. Two identical
additional resource probes cover normal/datafile/image-resource lifecycles:
handle tags **0/1/2**, registration/normal loader flags, repeated handles/refcounts,
retained resource usability, final unload and reload. Each matches **31 stdout /
1 checked path stderr** lines, **12 complete payload/query observations**, and
**9 loads / 9 unloads**. Every loaded policy winner also reports the complete
resource bytes/query result for comparison against the independent expectation.

## API, entry, genuine caller SEH and lifecycle

Each lane runs two identical full probes. Each matches **2,991 source-modeled
stdout lines** and checks:

- Ordinary LoadLibraryA, exact absolute mapped path, architecture, console
  subsystem 6.0/OS 4.0, IMAGE_DLL/nonexported executable entry, preference clear,
  one version resource, no TLS/bound/delay/CLR startup. Supported 512/4096
  alignment is asserted separately, not printed in comparison traces.
- Twelve exact named/direct-code ordinal exports; no holes/forwarders/startup
  aliases. Nine missing names and ordinals **0/13/65535**. Exact resolved kernel32
  import inventory, genuine loader registration/attach/no-thread-call flags.
- **2,880 guarded entry cases**: six instances × five reserved pointers × eight
  reasons × four backend BOOLs × three phases. Reversible Disable IAT hook checks
  attach-only full-width argument, result 1 regardless of backend BOOL,
  last-error, unchanged buffers, stack pointer and automatic guards.
- **72 stub catches + one local positive control = 73 catches**. Genuine nested
  automatic caller `__try`/`__finally`/`__except` frames check post-unwind guards/
  SP, abnormal-finally, normal continuation, persistent payload pointers after
  stack clobbering and continued process/DLL usability. Only observation storage
  is static, preserving the verified x86 arrangement; SEH frames remain automatic.
- Six name/ordinal invocations per export over the lifecycle, including **24
  retry cases**: the RaiseException IAT hook returns twice with stable argument-
  array/string pointers, then really raises on call 3. Require `80000100`, flag 1,
  two persistent strings (`pwrshplugin.dll`, exact export). Both IATs are restored.
- Repeated-load refcounts, joined worker/no-thread flags, unload/loader removal,
  two reloads. Count-sized C seen array rejects duplicates and invalid ordinals;
  disjoint PE32/PE32+ mutation fixtures prove ordinal-one lookup independent of
  alphabetical order, including the late table entries.

Initial unwind: catches=49/stubs=48/retry=24/controls=1; each reload adds twelve
catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=73 stubs=72 retry=24 controls=1
```

**All stderr retained:** **74 x64 / 147 x86 lines**. Only the validated loaded
path becomes `loaded module: <MODULE>` and absolute ASLR caller PC becomes `<PC>`.
Dispatcher names/messages/order/count and caller module+offset remain exact;
CRLF-to-LF is the only other normalization. Observed offsets:
`kernelbase.dll+0004e7dc` x64, `kernelbase.dll+0004b499` x86. WoW64's doubled
messages are required. Unexpected safe_close/other diagnostics are never filtered.

### Complete negative outputs and consumed mutations

All rejection controls require exit **91**, complete independent stdout prefixes
and entire stderr, not substrings. Last-error is retained as canonical decimal
u32, not compared for success-path assertions. Exact missing-native failure:
`pwrshplugin failure: ordinary LoadLibraryA (last-error=126)\n`, empty stdout.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| prefer-native SET | 0 | 2 | 2 |
| altered entry | 16 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered stub module payload | 980 | 5 | 7 |
| wrong resource handle | 1 | 2 | 2 |
| altered version under positive query contract | 1 | 2 | 2 |
| missing explicit native path | 0 | 1 | 1 |

The corrupted exception identity is exactly `Xwrshplugin.dll`. Dispatcher checks
require the local control followed by this altered module's ordinal-one call,
then the exact payload assertion. Adversarial helpers reject unexpected stdout/
stderr, late assertions, malformed errors, wrong paths/reasons, missing/reordered
diagnostics and missing newlines. Missing native paths cannot fall back.

Resource mutation changes one UTF-16 character: `Wine powershell plugin` →
`Xine powershell plugin`. Explicit altered-observation mode must see exactly that
mutation in all twelve leaves and version queries (**31 stdout / 1 stderr**).
The unchanged expectation must reject it, and the ordinary positive query mode
must fail on the changed description. Wrong-handle substitutes the probe's own
module and fails before printing any resource payload.

Marked builtin mutations overlay the **actual installed Wine DLL read-only**
after kill **and** wait, rather than trusting a marked target copy that may
redirect to unchanged bytes. An unmarked installed copy must pass all API and
resource checks under native-only loading; this is reference evidence, not a
fresh-native implementation pass. Probe import allowlisting rejects pwrshplugin,
CLR/PowerShell/WSMan backends, unknown and duplicate DLLs. Actual imports are
kernel32 + eight explicit UCRT API sets; x86 additionally msvcrt `_except_handler3`.

## Full 24-case real policy matrix

Builtin bit clear/set × candidate bit clear/set × default/n/n,b/b/b,n/disabled.
Ordinary both-clear/default selects **builtin**. Artificial builtin bit set
selects native under default; candidate bit does not control selection. Explicit
n/n,b select native, b/b,n builtin, disabled fails 126. Each completed reference
and fresh-native matrix observed **10 native / 10 builtin / 4 disabled**, on both
architectures; the initial x86 native-matrix failure remains recorded below.

Competition uses regular native files only in the private prefix's recognized
system32/syswow64 directory. The version's Microsoft CompanyName means the
app-local no-version heuristic is not applicable; system-directory competition
also avoids relying on app-local behavior. Default removes WINEDLLOVERRIDES;
disabled uses `pwrshplugin=`. No WINEDLLPATH/global registry writes. Every case
overlays the actual installed builtin, then kills **and** waits before files or
overlays change or another process starts.

Winner proof combines mapped builtin marker/classification with FNV-1a64 over the
mapped 64-byte DOS header, not pathname alone. Tags: `MPF-PWRSHP-NAT01` and
`MPF-PWRSHP-BLT01`. Observed fingerprints:
`native=dd45a49d2681ad40`, `builtin=9b90faa1afbddfed`; expectations are computed
from actual competitor bytes, never these recorded values. All twenty loaded
winners per matrix compare all 928 resource bytes: **2 stdout / 1 path stderr**
lines. Disabled cases have one stdout line and empty stderr.

## Safety, compile details and evidence

Every Wine command, including init/version/kill/wait, uses unchanged mandatory
`mpf-vga-runtime/tests/data/sandbox.rs`: bounded timeout/bwrap, private cleared
environment/network, read-only host except target, target-local HOME/cache/temp/
shm, masked run, minimal devices and null stdin. Cleanup attempts kill **and** wait
also on failures. The earlier standalone audit found **7 API + 26 policy cleanup
pairs per architecture**, **66 pairs for those baselines**, not paired-run totals.
A **4 GiB free-space guard** precedes large prefix/build writes.
Safe archival validates canonical target/work/output ancestors and regular files,
rejects collisions before rename, and has target-only RAII symlink/escape tests.

C uses strict Clang `-fms-extensions -std=c11 -O1` warnings and matching MinGW link
`--fatal-warnings`. x64 uses GNU Windows directly. x86 preprocesses GNU Windows
headers, compiles as MSVC ABI, removes optional `.sxdata` metadata and links a tiny
msvcrt `_except_handler3` import library. SEH frames/registrations/scope/unwind
code and the module under test are not patched.

Earlier standalone oracle validation used bounded `target/phase5-runner/run.py`,
direct rustc/clippy-driver, no Cargo/fresh-native build at that stage and no
duplicate successful baselines. These historical counts remain separate from
the integrated results below:

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `pwrshplugin-source-inspect.log` | pinned metadata/generation-source inspection |
| `pwrshplugin-oracle-compile.log` | direct rustc `--test -D warnings`: pass |
| `pwrshplugin-oracle-helpers.log` | 25 passed, 2 ignored, 0 failed |
| `pwrshplugin-oracle-clippy.log` | strict `-D warnings`: pass |
| `pwrshplugin-oracle-fmt-check.log` | owned Rust files only, skip children: pass |
| `pwrshplugin-baseline-x64.log` | first installed baseline pass, 49.41 s |
| `pwrshplugin-baseline-x86.log` | first installed baseline pass, 54.63 s |
| `pwrshplugin-evidence-audit.log` | source/inventory/version/allbytes/controls/policy/imports/confinement/cleanup: pass |

Recorded standalone artifact locations below `target/pwrshplugin-runtime-live-oracle/`:

- x64: `baseline-2-1797527900280850190/`
- x86: `baseline-2-1797527901102254257/`

Retained: all source hashes, installed reference, compile/link/import audit,
independent expected API/resource/hex traces, raw/normalized probes and controls,
all policy expected/observed cases/fingerprints, invocations/statuses and cleanup.
Installed images: **53,520 bytes x64** / DllCharacteristics `0x160`, **45,337 bytes
x86** / `0x140`; preference clear and identical exact 928-byte version payload.
Initialization/compiler/cleanup streams are separate retained artifacts.

## Observed integrated evidence

Retained validation logs below `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`pwrshplugin-live-x64-paired.log`](../../../target/phase5-runner/pwrshplugin-live-x64-paired.log) | **1 passed**, 26 filtered, 58.20 s; first attempt |
| [`pwrshplugin-live-x86-paired.log`](../../../target/phase5-runner/pwrshplugin-live-x86-paired.log) | **FAILED: 0 passed / 1 failed**, 26 filtered, 52.66 s; native policy extra diagnostic |
| [`pwrshplugin-live-x86-paired-confirm.log`](../../../target/phase5-runner/pwrshplugin-live-x86-paired-confirm.log) | **1 passed**, 26 filtered, 62.76 s; unchanged confirmation |
| [`pwrshplugin-host-integrated.log`](../../../target/phase5-runner/pwrshplugin-host-integrated.log) | **505 passed**: 3 runtime + 25 oracle helpers + 473 xtask unit + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`pwrshplugin-model-contract.log`](../../../target/phase5-runner/pwrshplugin-model-contract.log) | Portable `--lib`: **7 passed**, not native ABI/resource/SEH proof |
| [`pwrshplugin-clippy-integrated.log`](../../../target/phase5-runner/pwrshplugin-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`phase5-six-dll-final-regression.log`](../../../target/phase5-runner/phase5-six-dll-final-regression.log) | **633 passed** across six runtimes/oracle helpers and xtask; 12 live ignored, known hanging watch test excluded |
| [`phase5-six-model-final-regression.log`](../../../target/phase5-runner/phase5-six-model-final-regression.log) | **28 passed** across the six portable model libraries |

Each clean focused pair completed its own full builtin and fresh-native
API/resource lanes, including strict negatives and one full **24-case policy
matrix per lane**. Each API
lane repeats the complete **2,991 stdout / 74 x64 or 147 WoW64 stderr** trace;
each resource lifecycle probe matches **31 stdout / 1 checked-path stderr**,
including wrong-handle/altered-version controls. All loaded policy winners
compare every one of the 928 resource bytes and version queries. Main ran only
the focused paired selection, **not the full aggregate live suite**; host helpers
were tested separately.

The initial x86 attempt reached `policy-native/case-b1-n1-disabled`: stdout
matched and the process exited **0**, but expected empty stderr instead had:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

The strict validator rejected the extra line; the reported failure was
unexpected stderr, not a candidate API/resource mismatch. Its log records
`target/pwrshplugin-runtime-live-oracle/paired-12-1797528547673451532/policy-native/`.
The unchanged full focused confirmation passed. Original failure and successful
confirmation remain separate retained logs; no diagnostic filtering, suppression
or conversion of the failed attempt into a pass. x64 pairing and both earlier
standalone baselines passed on their first attempts.

Independent [native PE/source review](../../../target/phase5-runner/pwrshplugin-review-native-pe.log)
passed; [retained-baseline replay](../../../target/phase5-runner/pwrshplugin-review-retained-baselines.log)
passed **26 tests** (25 helpers + offline replay), 2 live ignored; and
[resource/source/control-consumption review](../../../target/phase5-runner/pwrshplugin-review-resource-consumption.log)
passed. The [final paired-artifact replay](../../../target/phase5-runner/pwrshplugin-review-final-pairs.log)
also passed on both architectures. These offline checks are not new live pairings.
The earlier preparation
[`pwrshplugin-generate-agent.log`](../../../target/phase5-runner/pwrshplugin-generate-agent.log)
retains a format-resolution failure before the builder file existed; later
host/build checks passed. It was not a live/test failure.

## Main-owned fresh-native pairing

The focused test completed builtin API/resources/policy, archived previous
output, built a fresh candidate, then completed native API/resources/policy and
compared entire traces. [Bounded reproduction commands](../PORTING.md#native-pairing-reproduction-and-limits)
use the existing target-only runner and mandatory sandbox.

Select only **`native_pwrshplugin_matches_wine`**, which includes its own baseline,
resource checks, both complete policy matrices and fresh native build.

- `MPF_PWRSHPLUGIN_RUNTIME_LIVE=1`.
- Default x64; x86: `MPF_PWRSHPLUGIN_RUNTIME_TARGET=i686-pc-windows-gnu` and
  `MPF_PWRSHPLUGIN_RUNTIME_BUILD_STD=1`.
- Direct installed `MPF_CARGO` builds
  `cargo run --locked --offline -p xtask -- pwrshplugin-dll --target TRIPLE`, adding
  `--build-std` for x86. The CLI is wired.
- Fresh regular/unmarked output: `target/pwrshplugin-runtime/pwrshplugin.dll` or
  `target/pwrshplugin-runtime/i686/pwrshplugin.dll`, preference clear, exact resource.

Leave build-std unset for x64, which rejects that opt-in. Never invoke Wine
unsandboxed, including init/cleanup. The earlier installed-reference control
alone was not fresh-native proof; the focused integrated pairs above are.
No full aggregate live suite, legacy portable live success, native Windows,
real CLR/PowerShell services or workspace-wide validation is claimed.
**Phase 5 remains incomplete**: coverage is the pinned source-defined
stub/entry/resource/loader contract only.
