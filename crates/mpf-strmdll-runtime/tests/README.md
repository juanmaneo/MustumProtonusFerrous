# Independent strmdll.dll Wine/native oracle

Independent C caller-SEH probe and Rust host harness, adapted from the latest
winbio oracle plus ksuser's independent resource construction/lifecycles. Wine
**11.22**, source pin **`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`**.
No production resource, runtime implementation or builder is imported for
expectations; captured output is never promoted to the expected model.

**Status:** both installed baselines passed first attempt. Main's x86 focused
pair passed first attempt; the initial x64 pair **failed** on an extra
`safe_close()` diagnostic in reference policy before candidate build, then an
unchanged focused confirmation passed. Both successful pairs completed full
builtin/native API/resource checks, strict controls and **both 24-case policy
matrices**. Integrated host: **485 passed**; portable `--lib`: **1 passed**.
Main did not run a full aggregate live suite. Failed history and artifacts are
retained [below](#observed-integrated-evidence); no diagnostics were filtered.

One initial helper failure is retained: its provenance check rejected the word
`ksuser` in the resource header's attribution comment, not an actual resource
identity. The assertion was narrowed to `Wine ksuser` / `ksuser.dll`; the corrected
helpers passed. Those standalone baselines had no live failures, confirmation
runs or duplicate successes; the later x64 pairing failure/confirmation is
recorded separately, without diagnostic suppression.

## Pinned source contract

The Makefile is exactly:

```make
MODULE    = strmdll.dll

EXTRADLLFLAGS = -Wb,--prefer-native

VER_PRODUCTVERSION = 4,1,0,3936
```

All five exports are named unknown-signature raising **CODE** stubs, with literal
source order:

| Ordinal | Name |
| --- | --- |
| 1 | `CreateAsfFormatSet` |
| 2 | `NSSecurityLibraryInit` |
| 3 | `SelectCrabis` |
| 4 | `SelectHelper` |
| 5 | `SelectMediaStream` |

No module C or logger. Default winecrt0 BOOL entry calls
`DisableThreadLibraryCalls(instance)` only for exact attach reason 1, ignores its
return and reserved pointer, returns low BOOL 1 and preserves backend/incoming
last-error as appropriate. Exactly two runtime imports, both kernel32:
`DisableThreadLibraryCalls` and `RaiseException`. No TLS or other startup/backend.
Positive images require prefer-native **bit 0x10 at PE + 0x5e SET**; the negative
preference mutation **clears** only it.

### All 15 checked SHA-256 pins

Setup verifies every cached source before Wine execution:

| Path below `target/wine/` | SHA-256 |
| --- | --- |
| `dlls/strmdll/Makefile.in` | `e0b8a330ea6fc8d23496f7b6ecaeb7ac65bc7bf304eb75ffcb368cf35bad14ec` |
| `dlls/strmdll/strmdll.spec` | `0a29c93b4a4f3a487bf10c38bf22ac205d9541f14582d25838dddafe66fb769b` |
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

## Independent exact version resource

`data/resources.rs` constructs the entire expected version payload from
`common.ver`, `ntverp.h.in`, the Makefile's version tuple, makedep's generated
identity/description and WRC's encoding/alignment rules. It never reads the
production `strmdll.rc` or obtains expected bytes from an installed image.

Exactly one leaf: **RT_VERSION (16) / id 1 / language 0**, **876 bytes**; no named
or extra types/names/languages. The neutral resource language does not change the
version string-table key **040904B0** or translation **0409/04B0**.

- File/product version: **4.1.0.3936**.
- Company: `Microsoft Corporation`.
- Description: `Wine strmdll`.
- Internal/original filename: `strmdll.dll`.
- Product: `Wine 11.22`.
- Copyright: `Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)`.
- All 13 fixed DWORDs, every string/terminator, container schema and padding byte
  are exact. WRC container lengths are **716** (`StringFileInfo`, offset 92) and
  **680** (string table, offset 128), including trailing alignment.
- Expected payload SHA-256:
  `0e9ea4efe9211eab1cc2d3ddd7c220d1f6de82b7bf727aae3a9cc00ae05cba3f`.
  This is evidence of the independently constructed bytes, not a replacement
  for full-byte comparison. No version/build metadata is masked.

Host static checks walk the whole resource tree and compare all 876 bytes.
PE32/PE32+ fixtures reject malformed tree metadata/extents, all individual
payload-byte flips and one meaningful description mutation.

`data/resources.h` independently enumerates every resource through A/W APIs and
checks Find/FindEx/Enum/Size/Load/Lock/obsolete FreeResource. Guarded
`VerQueryValueW` checks all fixed fields, translation and eight exact strings,
including lengths/pointers and no writes to the buffer/guards. It dynamically
loads the OS `version.dll` query provider; no strmdll/media implementation is
linked or used for expectations.

Each full probe audits the resource at all three API load phases. Two additional
identical resource probes cover ordinary/datafile/image-resource loading, handle
tags **0/1/2**, registration/normal loader flags, repeated handles/refcounts,
retained resource usability, complete unload and reload. Each emits **31 stdout
lines / 1 checked path stderr line**, with **12 complete payload observations**,
**9 loads / 9 unloads** across all three modes. Each successful policy winner also
prints its full resource payload/query observation before the policy result.

## Entry, exports, real SEH and lifecycle

Each lane runs two identical full probes, matching **2,942 source-modeled stdout
lines** each:

- Ordinary `LoadLibraryA`, exact absolute mapped path, architecture, console
  subsystem 6.0/OS 4.0, IMAGE_DLL, nonexported executable entry, prefer-native set,
  exactly one version resource, no TLS/bound/delay/CLR directories. Supported
  512/4096 alignment is checked separately and not printed in paired traces.
- Five exact named/direct-code ordinal exports; no holes, forwarders or entry
  aliases. Nine missing names and ordinals **0/6/65535**. Exact kernel32 import
  names/count, resolved IAT, genuine loader registration/attach/no-thread flags.
- **2,880 guarded entry cases**: six instances × five reserved values × eight
  reasons × four backend BOOLs × three phases. Reversible Disable IAT hook checks
  full-width instance, attach-only dispatch, result 1 independent of backend
  result, last-error, buffers, stack pointer and automatic guards.
- **30 stub catches + one local positive control = 31 catches**, through genuine
  nested automatic caller `__try`/`__finally`/`__except` frames. Post-unwind SP,
  guards, abnormal-finally, normal continuation, persistent payload pointers
  after stack clobbering and continued process/DLL usability are checked.
  Only observation storage is static, preserving the verified x86 arrangement.
- Every export is invoked six times by name/ordinal over loads/reloads, including
  **10 retry cases**. RaiseException IAT hook returns twice with identical
  argument-array/string pointers, then really raises on call 3. Require
  `80000100`, noncontinuable flag 1, two persistent strings (`strmdll.dll` plus
  exact export). Both IATs are restored.
- Repeated-load refcounts, joined worker/no-thread-call flags, final unload and
  registration removal, then two reloads. Count-sized C seen array and disjoint
  PE32/PE32+ mutation fixtures retain duplicate/invalid ordinal protection;
  ordinal-one mutation finds ordinal one, not the alphabetically first name.

Initial unwind: catches=21/stubs=20/retry=10/controls=1; each reload adds five
catches/stubs. Final row:

```text
complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=31 stubs=30 retry=10 controls=1
```

All stderr is retained and validated: **32 lines x64**, **63 lines x86** (WoW64's
doubled diagnostics). Only the checked loaded path becomes
`loaded module: <MODULE>` and absolute ASLR caller PC becomes `<PC>`; messages,
export/module names, caller module+offset and order/count remain exact.
CRLF-to-LF is the only other normalization. Observed caller offsets remain
`kernelbase.dll+0004e7dc` (x64) and `kernelbase.dll+0004b499` (x86). Unexpected
`safe_close()` or any other diagnostics fail; none are filtered.

### Strict negative controls

All rejection controls require exit **91**, complete source-derived stdout and
entire stderr, not matching substrings. Last-error is retained as canonical u32
but not equated for success-path assertions. Exact missing native failure:
`strmdll failure: ordinary LoadLibraryA (last-error=126)\n`, empty stdout; no fallback.

| Control | stdout lines | x64 stderr | x86 stderr |
| --- | ---: | ---: | ---: |
| prefer-native CLEAR | 0 | 2 | 2 |
| altered entry | 9 | 2 | 2 |
| altered ordinal-one export | 1 | 2 | 2 |
| altered stub module payload | 973 | 5 | 7 |
| wrong resource handle | 1 | 2 | 2 |
| altered version under positive query contract | 1 | 2 | 2 |
| missing explicit native path | 0 | 1 | 1 |

The corrupted exception module is exactly `Xtrmdll.dll`. Dispatcher validation
requires the local positive control followed by this altered module's first
export, then the exact payload assertion. Adversarial helpers reject unexpected
stdout/stderr, late assertions, malformed last-error, wrong paths/reasons,
missing/reordered diagnostics and missing newlines.

The resource mutation changes one UTF-16 character, `Wine strmdll` →
`Xine strmdll`. A dedicated altered-observation mode must observe that exact
change in all 12 leaves and through VerQueryValueW (**31 stdout / 1 stderr**).
The unchanged expected trace must reject it, and the ordinary positive query
mode must fail on the changed string. Wrong-handle substitutes the probe's own
module and must fail before any resource bytes are reported.

Marked builtin mutations overlay the **actual installed Wine file read-only**
after kill **and** wait. A marked target copy alone could silently redirect to
unchanged installed bytes. An unmarked installed copy must pass all API/resource
checks under native-only loading; this is reference evidence, not a fresh-native
implementation pass. Probe import allowlisting rejects strmdll/media backends,
unknown and duplicate DLLs. Actual imports are kernel32 + eight explicit UCRT API
sets; x86 additionally msvcrt `_except_handler3`.

## Real prefer-native competition: 24 cases per lane

Builtin bit clear/set × candidate bit clear/set × default/n/n,b/b/b,n/disabled.
Default with builtin bit **set selects native**, clear selects builtin; the
candidate bit is observed but does not control selection. Explicit n/n,b select
native, b/b,n builtin, disabled fails 126. Both complete reference/fresh-native
matrices passed on each architecture, each observing **10 native / 10 builtin /
4 disabled**; the initial incomplete x64 reference matrix is retained below.
Artificial bit-clear policy cases do not weaken the positive API contract.

The native competitor is a regular file only in the private prefix's recognized
system32 (x64) / syswow64 (x86). This avoids relying on app-local heuristics:
strmdll's generated version includes `Microsoft Corporation`, so the pinned
`get_load_order()` app-local no-version special case does not apply. Default
removes WINEDLLOVERRIDES; disabled uses `strmdll=`. No WINEDLLPATH/global registry
writes. Each case overlays the real installed builtin, then kills **and** waits
before either competitor changes or another process starts.

Winner proof combines mapped builtin marker/classification and FNV-1a64 of the
mapped 64-byte DOS header, not pathname. Competitor tags are
`MPF-STRMDLL-NAT1` / `MPF-STRMDLL-BLT1`. Observed fingerprints were
`native=9c474d098b653068`, `builtin=26a6c118e86435db`; expectations are computed
from each actual competitor's bytes, never these recorded values. Every loaded
winner also emits and compares all 876 resource bytes against the independent
source expectation: **2 stdout lines / 1 path stderr**, versus disabled's one
stdout line and empty stderr.

## Safety, compilation and evidence

All Wine commands, including version/init/kill/wait, use unchanged mandatory
`mpf-vga-runtime/tests/data/sandbox.rs`: bounded timeout/bwrap, private cleared
environment/network, read-only host except target, target-local HOME/cache/temp/
shm, masked run, minimal devices, null stdin. Cleanup attempts kill **and** wait
also after failures. The earlier standalone-baseline audit found **7 API + 26
policy kill/wait pairs per arch**, **66 pairs for those baselines**, not paired
run totals. A **4 GiB free-space guard** precedes large prefix/build writes.
Archival checks canonical target/work/output ancestors and regular files, rejects
all collisions before rename, and has target-local RAII/symlink/escape fixtures.

C compiles with strict Clang `-fms-extensions -std=c11 -O1` warnings and matching
MinGW link `--fatal-warnings`. x64 uses GNU Windows directly. x86 preprocesses GNU
Windows headers, compiles as MSVC ABI, removes optional `.sxdata` metadata and
links a tiny msvcrt `_except_handler3` import library. SEH frames, registrations,
scope/unwind code and the module under test are not patched.

Earlier standalone validation used bounded `target/phase5-runner/run.py`, with
no Cargo/fresh-native builds at that stage. Historical counts and failures
remain unchanged:

| Log below `target/phase5-runner/` | Result |
| --- | --- |
| `strmdll-oracle-compile.log`, `strmdll-oracle-compile-2.log` | direct rustc `--test -D warnings`: pass |
| `strmdll-oracle-helpers.log` | retained initial provenance-helper failure: 24 passed, 1 failed, 2 ignored |
| `strmdll-oracle-helpers-2.log` | corrected helpers: 25 passed, 2 ignored, 0 failed |
| `strmdll-oracle-clippy.log`, `strmdll-oracle-clippy-final.log` | strict `-D warnings`: pass |
| `strmdll-oracle-fmt-check.log`, `strmdll-oracle-fmt-check-final.log` | owned Rust files, skip shared children: pass |
| `strmdll-baseline-x64.log` | first installed baseline pass, 38.77 s |
| `strmdll-baseline-x86.log` | first installed baseline pass, 41.83 s |
| `strmdll-evidence-audit.log` | source/inventory/all-resource-bytes/schema/controls/policy/imports/confinement/cleanup: pass |

Artifacts below `target/strmdll-runtime-live-oracle/`:

- [x64 `baseline-2-1797526670774647905/`](../../../target/strmdll-runtime-live-oracle/baseline-2-1797526670774647905/)
- [x86 `baseline-2-1797526671492255264/`](../../../target/strmdll-runtime-live-oracle/baseline-2-1797526671492255264/)

They retain all 15 hash checks, installed reference, compiler/link/import audit,
independent expected API/resource/hex traces, raw/normalized probe and control
streams, all policy expected/observed cases, fingerprints, invocations/statuses
and cleanup evidence. Installed references: **53,520 bytes x64**, DllCharacteristics
`0x170`; **45,337 bytes x86**, `0x150`. Prefer-native set on both; identical exact
876-byte version resource. Compiler/init/cleanup streams remain separate artifacts.

## Observed integrated evidence

Retained logs below `target/phase5-runner/`, inspected without new Wine,
builds or Rust tests for this documentation update:

| Log | Observed result |
| --- | --- |
| [`strmdll-live-x86-paired.log`](../../../target/phase5-runner/strmdll-live-x86-paired.log) | **1 passed**, 26 filtered, 99.99 s; first attempt |
| [`strmdll-live-x64-paired.log`](../../../target/phase5-runner/strmdll-live-x64-paired.log) | **FAILED: 0 passed / 1 failed**, 26 filtered, 35.53 s; reference policy, before candidate build |
| [`strmdll-live-x64-paired-confirm.log`](../../../target/phase5-runner/strmdll-live-x64-paired-confirm.log) | **1 passed**, 26 filtered, 86.41 s; unchanged confirmation |
| [`strmdll-host-integrated.log`](../../../target/phase5-runner/strmdll-host-integrated.log) | **485 passed**: 3 runtime + 25 oracle helpers + 453 xtask unit (19 strmdll builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`strmdll-model-contract.log`](../../../target/phase5-runner/strmdll-model-contract.log) | Portable `--lib`: **1 passed**, not native ABI/resource/SEH proof |
| [`strmdll-clippy-integrated.log`](../../../target/phase5-runner/strmdll-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |

Successful paired artifacts below `target/strmdll-runtime-live-oracle/`:

- [x86 `paired-5-1797527268164602343/`](../../../target/strmdll-runtime-live-oracle/paired-5-1797527268164602343/)
- [x64 confirmation `paired-5-1797527375967452346/`](../../../target/strmdll-runtime-live-oracle/paired-5-1797527375967452346/)

Each retains `paired-summary.txt`, successful build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`. Both API lanes match twice against complete independent
2,942-line stdout and 32/63-line normalized stderr. Both resource lifecycles
match twice at **31 stdout / 1 checked path stderr**, with exact wrong-handle,
altered-observation and positive-mode version-rejection controls. Both complete
24-case matrices compare all 876 resource bytes/queries for each loaded winner,
as well as selection/classification/fingerprints. Fresh candidates match
current standalone outputs byte-for-byte. Main ran **only the focused paired
selection**, not the full aggregate live suite; helpers were tested separately.

The [failed x64 attempt](../../../target/strmdll-runtime-live-oracle/paired-5-1797527267189738641/)
completed builtin API/resources, then failed in
`policy-reference/case-b1-n0-default`: stdout exactly matched the expected
resource/policy output and the process exited **0**, but stderr contained an
extra line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

The strict validator rejected it before candidate build or native execution;
no build-candidate status/native lane exists in that attempt. The unchanged
full focused x64 confirmation passed. Initial failure, clean confirmation and
raw diagnostics remain retained, never filtered or relabeled as a pass. x86
pairing and both standalone baselines passed first attempt.

Independent [native PE/source review](../../../target/phase5-runner/strmdll-review-native-pe.log)
passed; [retained-baseline replay](../../../target/phase5-runner/strmdll-review-retained-baselines.log)
passed **26 tests** (25 helpers + offline replay), 2 live ignored;
[resource/source/control-consumption review](../../../target/phase5-runner/strmdll-review-resource-consumption.log)
also passed, including exact resource normalization and all installed/native
version bytes. These offline reviews are not additional live runs.

## Main-owned fresh-native pairing

The focused test completed builtin API/resources/policy, archived old output,
built a fresh candidate, then completed native API/resources/policy and compared
entire traces. [Bounded reproduction commands](../PORTING.md#native-pairing-reproduction-and-limits)
use the existing target-only runner and mandatory Wine sandbox.

Select only **`native_strmdll_matches_wine`**, which includes its own baseline,
resources, both complete policy matrices and fresh native build; avoid duplicate
standalone baseline successes.

- `MPF_STRMDLL_RUNTIME_LIVE=1`.
- Default x64; x86: `MPF_STRMDLL_RUNTIME_TARGET=i686-pc-windows-gnu` plus
  `MPF_STRMDLL_RUNTIME_BUILD_STD=1`.
- Direct installed `MPF_CARGO` builds
  `cargo run --locked --offline -p xtask -- strmdll-dll --target TRIPLE`, adding
  `--build-std` for x86.
- Fresh regular/unmarked outputs: `target/strmdll-runtime/strmdll.dll` or
  `target/strmdll-runtime/i686/strmdll.dll`, prefer-native set and exact resource.

Leave build-std unset for x64, which rejects that opt-in. Never invoke Wine
unsandboxed, including init/cleanup. No full aggregate live suite, legacy
portable live success, native Windows, functional media/security APIs or
workspace-wide validation is claimed. **Phase 5 remains incomplete**: evidence
covers the pinned source-defined stub/entry/resource/loader contract only.
