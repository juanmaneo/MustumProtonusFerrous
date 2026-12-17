# Native `strmdll.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/strmdll/Makefile.in`](../../target/wine/dlls/strmdll/Makefile.in),
[`strmdll.spec`](../../target/wine/dlls/strmdll/strmdll.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c) and
[`stub.c`](../../target/wine/libs/winecrt0/stub.c). Generated version metadata
comes from [`include/common.ver`](../../target/wine/include/common.ver),
`include/ntverp.h.in`, `include/verrsrc.h`, `tools/makedep.c` and
`tools/wrc/genres.c`. The oracle checks [all 15 source hashes](tests/README.md#all-15-checked-sha-256-pins).

## Source-defined contract

This is **Wine-stub compatibility, not working ASF/media-stream or security
APIs**. There is no module C implementation or logger. The Makefile requests
`--prefer-native` and `VER_PRODUCTVERSION = 4,1,0,3936`; absence of a module
`.rc` does **not** mean absence of resources: Wine generates its version resource.
The [runtime](src/lib.rs) and [x64](strmdll.def)/[x86](strmdll-i686.def)
definitions expose five named, unknown-signature raising **CODE** exports,
not data or forwarders. Ordinals follow literal spec order:

| Ordinal | Name |
| --- | --- |
| 1 | `CreateAsfFormatSet` |
| 2 | `NSSecurityLibraryInit` |
| 3 | `SelectCrabis` |
| 4 | `SelectHelper` |
| 5 | `SelectMediaStream` |

The shared helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. Two `ULONG_PTR` payloads point to
persistent NUL-terminated `"strmdll.dll"` and the exact export name. Naked
stubs preserve argument-array/string pointers across retries and reread the
IAT if RaiseException returns. x64 reserves 56 bytes with SEH metadata; x86
uses call/pop-relative module/function/IAT addressing and only volatile
scratch registers. Unknown-signature exports never return or invent caller
argument cleanup.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns TRUE (1).
Attach preserves the backend's last-error; nonattach preserves incoming
last-error. The [portable model](../mpf-strmdll/src/lib.rs) returns exception
records instead of raising. Its constants/version tuple are not native ABI,
entry, resource, SEH or loader proof; portable omissions are not native omissions.

## Image, exact resource and preference policy

An ordinary **unmarked native DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable
entry. The dependency-free `no_std` staticlib has no allocator, TLS, CRT startup
or logger. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loading/exception dispatch remain dependencies. No builtin
DLL blob or other strmdll/media implementation is linked.

The source-owned [`strmdll.rc`](strmdll.rc) reproduces exactly one neutral
**RT_VERSION (16) / id 1 / language 0** leaf, **876 bytes**, identical on both
architectures. File/product version is **4.1.0.3936**, description **Wine strmdll**,
company **Microsoft Corporation**, internal/original filename **strmdll.dll**,
product **Wine 11.22**, and copyright is the pinned Wine project's 1993–2026
text. Neutral resource language does not change string-table key **040904B0**
or translation **0409/04B0**. All 13 fixed DWORDs, eight strings/terminators,
schema and padding bytes are exact; no version/build metadata is masked.

The [builder](../../xtask/src/strmdll_dll.rs) compiles the RC with matching
MinGW windres. After validating the complete expected COFF resource tree,
relocation and windres payload, it normalizes **only three valueless container
`wType` words (1 → 0) and two container lengths**: windres **714/678** become
Wine WRC **716/680** (`StringFileInfo` at payload offset 92 / string table at
128). WRC includes the final string's existing alignment padding in these
container lengths; leaf lengths stay unchanged. Regressions require exactly
five changed bytes (offsets 92/96/128/132/812), not arbitrary byte repair.
The full resulting tree and all 876 bytes are validated again, including in
the linked PE. Independent [oracle expectations](tests/data/resources.rs)
construct bytes from pinned sources, not the production RC or captured DLL.

Linking uses `-shared -nostdlib`, explicit entry/definitions, no implicit
exports/timestamp or x86 stdcall fixups. Whole-image validation covers mapped
ranges, exact exports/imports/resources, retry instructions/payloads and any
nonzero checksum; x64 requires **six complete unwind records** (five naked
stubs plus the nonleaf entry). Only after fresh bit-clear image validation does
the builder OR Wine's **0x10** `DllCharacteristics` extension at
`e_lfanew + 0x5e`, recompute a present nonzero checksum (leave zero zero), and
validate again. This is independent of builtin marking; no Wine signature is
added. The positive API bit is **SET**; its negative control **clears** only it.

The [24-case policy matrix](tests/README.md#real-prefer-native-competition-24-cases-per-lane)
toggles builtin bit × candidate bit × `default`, `n`, `n,b`, `b`, `b,n`, disabled.
Default consults the **builtin competitor's bit, not the candidate's**: source
builtin-set selects native; builtin-clear selects builtin. Candidate-bit
toggles are negative selection controls. Explicit orders win; disabled is
`strmdll=`. Private system-directory placement avoids app-local heuristics;
the pinned no-version special case also does not apply to this generated
Microsoft-company version resource. Winner proof checks mapped builtin
classification/marker **and actual raw DOS-header FNV1a64 fingerprint**, not
pathname alone. Reference and fresh-native matrices completed on both
architectures, each observing **10 native / 10 builtin / 4 disabled**; all 20
loaded winners compare the complete version payload and queries. The initial
failed x64 reference matrix is retained separately below.

## Offline build and confinement

From `/home/neo/dev/mustum`, using the existing bounded target-only runner
(commands documented, not executed for this update):

```sh
python3 -B target/phase5-runner/run.py 420 strmdll-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- strmdll-dll --target x86_64-pc-windows-gnu
python3 -B target/phase5-runner/run.py 420 strmdll-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- strmdll-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/strmdll-runtime/strmdll.dll` and
`target/strmdll-runtime/i686/strmdll.dll`. Standalone packages/lockfiles, caches,
HOME/XDG/temp and staging stay below `target/`. Requires Rust with naked
assembly, matching MinGW tools/import libraries and windres, bwrap and timeout.
The runner supplies direct installed tools/seeded offline Cargo state,
read-only host/source, no network and no automatic installation. x64 uses
installed Windows GNU `core`; x86 `--build-std` uses installed Rust
`library/core` and `library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`,
`-Z build-std=core` and installed-vendor replacement. No downloads or
installed-source/workspace-lock edits. Standalone x86 may omit build-std only
with matching Windows GNU core installed; paired x86 requires the opt-in below.

Every Wine invocation, including version/init/cleanup, must use the existing
mandatory sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only
host/source, private network and bounded processes. Cleanup attempts wineserver
**kill AND wait**, including after failure. Fail closed below **4 GiB** free
before large writes. Preserve raw evidence; reject unsafe ancestors, aliases
and archive collisions; unlink private-prefix leaf aliases before create-new.
Builtin mutations read-only overlay controlled copies on the **actual installed
DLL** after kill/wait: a marked target copy alone may redirect to unchanged
installed bytes. No host DLL/registry writes or unsandboxed Wine. x86 caller-SEH
setup uses dlltool's **absolute target-local `--temp-prefix`**; TMPDIR alone
does not keep intermediates out of read-only cwd. Builder staging copies
Cargo-owned archives to private inodes and installs atomically; trusted tools
and no hostile concurrent path mutation are assumed.

## Observed integrated evidence

Retained logs inspected without rerunning builds, Rust tests or Wine:

| Log below `target/phase5-runner/` | Observed result |
| --- | --- |
| [`strmdll-live-x86-paired.log`](../../target/phase5-runner/strmdll-live-x86-paired.log) | **1 passed**, 26 filtered, 99.99 s; first attempt |
| [`strmdll-live-x64-paired.log`](../../target/phase5-runner/strmdll-live-x64-paired.log) | **FAILED: 0 passed / 1 failed**, 26 filtered, 35.53 s; reference-policy extra diagnostic before candidate build |
| [`strmdll-live-x64-paired-confirm.log`](../../target/phase5-runner/strmdll-live-x64-paired-confirm.log) | **1 passed**, 26 filtered, 86.41 s; unchanged confirmation |
| [`strmdll-host-integrated.log`](../../target/phase5-runner/strmdll-host-integrated.log) | **485 passed**: 3 runtime + 25 oracle helpers + 453 xtask unit (including 19 strmdll builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`strmdll-model-contract.log`](../../target/phase5-runner/strmdll-model-contract.log) | Portable `--lib`: **1 passed**, not native ABI/resource/SEH proof |
| [`strmdll-clippy-integrated.log`](../../target/phase5-runner/strmdll-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |

Successful paired artifacts under `target/strmdll-runtime-live-oracle/`:

- [x86 `paired-5-1797527268164602343/`](../../target/strmdll-runtime-live-oracle/paired-5-1797527268164602343/)
- [x64 confirmation `paired-5-1797527375967452346/`](../../target/strmdll-runtime-live-oracle/paired-5-1797527375967452346/)

Both retain `paired-summary.txt`, successful fresh build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`. Both API lanes match twice against complete independent
stdout/normalized diagnostics; both resource lifecycles match twice at **31
stdout / 1 checked path stderr**, with strict wrong-handle/altered-version
controls. Both 24-case matrices passed, including all 876 resource bytes and
queries for every loaded winner. Fresh candidates match current standalone
outputs byte-for-byte. Main ran **only the focused paired selection**, not a
full aggregate live suite; host helpers were tested separately.

The [initial failed x64 artifacts](../../target/strmdll-runtime-live-oracle/paired-5-1797527267189738641/)
retain complete builtin API/resource checks followed by the failure in
`policy-reference/case-b1-n0-default`: exact expected stdout and **exit 0**, but
an extra stderr line:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

The strict validator rejected it **before candidate build/native execution**;
there is no candidate-build status or native lane in that failed attempt. The
unchanged full focused x64 confirmation passed. Failed and successful logs/raw
streams remain intact; no filtering, suppression or retrospective pass claim.
x86 pairing and both earlier standalone baselines passed first attempt.

Independent [native PE/source review](../../target/phase5-runner/strmdll-review-native-pe.log)
passed. [Retained-baseline replay](../../target/phase5-runner/strmdll-review-retained-baselines.log)
passed **26 tests** (25 helpers + offline replay), 2 live ignored;
[resource/source/control-consumption review](../../target/phase5-runner/strmdll-review-resource-consumption.log)
also passed, including exact windres-to-WRC changes and full installed/native
version bytes. These offline reviews are not additional live runs.

### Earlier standalone evidence

Historical counts and the initial helper failure remain distinct from the
integrated results:

| Log below `target/phase5-runner/` | Observed result |
| --- | --- |
| [`strmdll-baseline-x64.log`](../../target/phase5-runner/strmdll-baseline-x64.log) | **1 passed**, 26 filtered, 38.77 s; first attempt |
| [`strmdll-baseline-x86.log`](../../target/phase5-runner/strmdll-baseline-x86.log) | **1 passed**, 26 filtered, 41.83 s; first attempt |
| [`strmdll-oracle-helpers.log`](../../target/phase5-runner/strmdll-oracle-helpers.log) | **FAILED**: 24 passed / 1 failed / 2 live ignored; overbroad provenance assertion (below) |
| [`strmdll-oracle-helpers-2.log`](../../target/phase5-runner/strmdll-oracle-helpers-2.log) | Corrected helpers: **25 passed**, 2 live ignored, 0 failed |
| [`strmdll-host-agent.log`](../../target/phase5-runner/strmdll-host-agent.log) | **19 builder + 3 runtime passed**; 25 standalone-harness tests filtered |
| [`strmdll-build-x64-agent.log`](../../target/phase5-runner/strmdll-build-x64-agent.log), [`strmdll-build-x86-agent.log`](../../target/phase5-runner/strmdll-build-x86-agent.log) | First and repeated standalone builds passed; not native live proof |
| [`strmdll-pe-audit-agent.log`](../../target/phase5-runner/strmdll-pe-audit-agent.log), [`strmdll-final-agent.log`](../../target/phase5-runner/strmdll-final-agent.log) | Exact five callable stubs, two imports, version resource, preference/checksum; six x64 unwind records; x86 PIC stubs |
| [`strmdll-evidence-audit.log`](../../target/phase5-runner/strmdll-evidence-audit.log) | Source/inventory/all-version-bytes/schema/controls/policy/imports/confinement/cleanup audit passed; no new Wine |

The initial `five_auto_ordinals_resources_and_policy_contract_are_independent`
helper wrongly rejected `ksuser` in the independent resource header's
attribution comment. The check was narrowed to actual identities `Wine ksuser`
/ `ksuser.dll`; the corrected 25-helper run passed. This was a host assertion
false failure, not a resource mismatch or live failure. Original logs remain;
those standalone baselines had no live failures or confirmation runs.
[Standalone validation](tests/README.md#safety-compilation-and-evidence) also
records direct rustc `--test -D warnings`, strict Clippy and owned-file
formatting; these earlier checks are separate from the integrated results.

Artifacts below `target/strmdll-runtime-live-oracle/`:

- [x64 `baseline-2-1797526670774647905/`](../../target/strmdll-runtime-live-oracle/baseline-2-1797526670774647905/)
- [x86 `baseline-2-1797526671492255264/`](../../target/strmdll-runtime-live-oracle/baseline-2-1797526671492255264/)

Each retains 15 source pins, installed reference, compile/link/import audit,
independent expected API/resource/hex traces, raw/normalized output and controls,
all policy cases/fingerprints, invocation/status and kill/wait records. The
unmarked installed-reference control is not a fresh-native implementation pass.

Each repeated full probe/reference matches **2,942 stdout lines**, **32 x64 /
63 WoW64 stderr lines** including checked path: **2,880 entry cases, 30 stub
catches + 1 local positive SEH control, 10 retry cases**. Nested caller SEH and
guards stay automatic; only observation storage is static. Retry hooks return
twice, then genuinely raise; noncontinuable exceptions are never resumed. Only
verified module path and absolute ASLR PCs are normalized, plus CRLF to LF.
WoW64 retains both dispatcher lines, **16-hex then 8-hex PC** per exception;
caller offsets/messages/order/counts remain exact. Unexpected diagnostics,
including `safe_close()`, are never filtered.

[Resource probes](tests/README.md#independent-exact-version-resource) each match
**31 stdout / 1 checked path stderr**: ordinary/datafile/image-resource modes,
handle tags 0/1/2, registration/refcounts, retained usability, complete unload
and reload; **9 loads / 9 unloads, 12 complete payload/query observations**.
A/W enumeration/find/size/load/lock/free and guarded `VerQueryValueW` inspect
all bytes, fixed fields, translation and eight strings. The probe dynamically
uses OS `version.dll`, not a target/media backend or runtime import.

[Strict negatives](tests/README.md#strict-negative-controls) require exit 91,
**entire expected stdout prefixes and full stderr**, never substrings. They
cover preference-clear, entry, ordinal-one name, `Xtrmdll.dll` exception payload,
wrong resource handle and altered version. `Wine strmdll` → `Xine strmdll` must
be observed exactly in all 12 leaves/queries by the altered mode (31/1 lines),
rejected by the unchanged expectation, and rejected by positive query mode.
Wrong-handle must reject before reporting resource bytes. Reasons/newlines,
canonical decimal `u32` last-error and exact payload assertions/dispatchers are
checked. Missing explicit native path requires empty stdout and exactly
`strmdll failure: ordinary LoadLibraryA (last-error=126)\n`: no fallback.

## Native pairing reproduction and limits

`native_strmdll_matches_wine` completed its own builtin API/resources/policy,
archived old output, built a fresh candidate, then completed native
API/resources/policy and compared full stdout/normalized diagnostics. Select
only that test: it already includes a baseline. Bounded reproduction commands
from the repo root (not executed for this documentation update):

```sh
python3 -B target/phase5-runner/run.py 900 strmdll-doc-paired-x64 \
  MPF_STRMDLL_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-strmdll-runtime --test live_runtime_oracle \
  native_strmdll_matches_wine -- --ignored --exact --nocapture
python3 -B target/phase5-runner/run.py 900 strmdll-doc-paired-x86 \
  MPF_STRMDLL_RUNTIME_LIVE=1 MPF_STRMDLL_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_STRMDLL_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-strmdll-runtime --test live_runtime_oracle \
  native_strmdll_matches_wine -- --ignored --exact --nocapture
```

The runner supplies direct installed `MPF_CARGO`; x64 is default. Leave
build-std unset for x64, which rejects that opt-in. See
[integration instructions](tests/README.md#main-owned-fresh-native-pairing).
No full aggregate live suite, native Windows, functional media/security APIs,
legacy portable live success or workspace-wide validation is claimed. This
proves the pinned source-defined stub/entry/resource/loader contract only;
**Phase 5 remains incomplete**.
