# Native `winbio.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/winbio/Makefile.in`](../../target/wine/dlls/winbio/Makefile.in),
[`winbio.spec`](../../target/wine/dlls/winbio/winbio.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c) and
[`stub.c`](../../target/wine/libs/winecrt0/stub.c). Winebuild generates upstream
stub entry points in `tools/winebuild/import.c`.

## Source-defined contract

This is **Wine-stub compatibility, not working biometric APIs or a biometric
backend**. The Makefile declares only `MODULE = winbio.dll`: no module C,
resources, logger, `IMPORTLIB` or `--prefer-native`. The [runtime](src/lib.rs)
and [x64](winbio.def)/[x86](winbio-i686.def) definitions expose **74 named,
unknown-signature raising CODE exports**, not data or forwarders:

- Explicit ordinal **1**: `WinBioNotifyPasswordChange`.
- Explicit ordinal **2**: `_BioLogonIdentifiedUser`, **named, not NONAME**.
  Its single leading underscore is part of both export and payload identity,
  not optional decoration.
- The 72 `@ stub` declarations receive ordinals **3–74** in source order,
  ending at `WinBioWait`. This order is nonalphabetical; sorted PE name tables
  must not determine ordinals. Boundaries 63/64/65 are `WinBioRemoveCredential`,
  `WinBioSetCredential`, `WinBioSetMSACredential`.

The shared helper is **`libs/winecrt0/stub.c`**, not
`dlls/ntdll/exception.c`: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop, not
`RtlRaiseException` or a `FIXME` logger. Two `ULONG_PTR` payloads point to
persistent NUL-terminated `"winbio.dll"` and the exact function name. Native
stubs keep argument-array/string pointers stable across retries and reread the
IAT slot if RaiseException returns. Naked x64 assembly reserves 56 bytes with
SEH metadata; x86 uses call/pop-relative module/function/IAT addressing and
only volatile scratch registers. Never-returning unknown-signature stubs do
not invent signatures or caller-argument cleanup.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and reserved pointer, and always returns TRUE (1).
Attach preserves the backend's last-error; nonattach preserves incoming
last-error. The [portable model](../mpf-winbio/src/lib.rs) returns records
instead of raising: its constants/payloads are not native ABI, entry, SEH or
loader proof. Portable omissions are not native omissions.

## Image, inventory capacity and loader policy

An ordinary **unmarked native DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and executable
nonzero entry. The dependency-free `no_std` staticlib has no allocator, TLS,
CRT initialization or logger. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`; OS loading/exception dispatch
remain dependencies. No builtin DLL blob or other biometric implementation is
linked.

The [builder](../../xtask/src/winbio_dll.rs) links `-shared -nostdlib` with
explicit entry/definitions, no implicit exports/timestamp or x86 stdcall
fixups. Before create-new/atomic installation it validates headers,
nonoverlapping mappings, exact imports/exports, name-to-ordinal mapping,
retry instructions/payloads and any nonzero checksum. **No preference-bit
normalization is permitted:** exact `DllCharacteristics` is **0x160 x64 /
0x140 x86**, with Wine's **0x10 extension CLEAR**. A set bit is rejected, not
silently cleared or ORed. The API negative control sets only that bit.

x64 requires **75 complete unwind records**: all 74 stubs plus the nonleaf
entry, each exactly once. Builder coverage uses a count-sized boolean array,
not a 64-bit mask. Independent C tracking also covers all 74 names with bounds,
duplicates, guards and explicit 63/64/65/74 boundary checks. Ordinal-aware
synthetic fixtures mutate ordinal three to `AardvarkControl`, preserving
underscore-prefixed ordinal two at the end of the sorted name table. See
[inventory regressions](tests/README.md#inventory-capacity-and-ordinal-aware-fixtures).

The [real policy matrix](tests/README.md#full-24-case-real-policy-matrix) has
**24 cases per lane**: builtin bit clear/set × candidate bit clear/set ×
`default`, `n`, `n,b`, `b`, `b,n`, disabled. Default consults the **builtin
competitor's bit, not the candidate's**. Both-clear/default selects **builtin**
(the source-positive case); builtin-set/default selects native (a mutation).
Candidate-bit toggles are negative selection controls, not a reason to weaken
the positive API clear-bit requirement. Explicit orders win; disabled is
`winbio=`, not a literal `disabled`. System-directory competition bypasses the
app-local no-version heuristic. Winner proof combines mapped builtin
classification/marker **and actual raw DOS-header FNV1a64 fingerprint**, not
pathname alone. Reference and fresh-native matrices passed on both
architectures, each observing **10 native / 10 builtin / 4 disabled**.

## Offline build and confinement

From `/home/neo/dev/mustum`, using the existing bounded target-only runner
(commands documented here, not executed for this update):

```sh
python3 -B target/phase5-runner/run.py 420 winbio-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- winbio-dll --target x86_64-pc-windows-gnu
python3 -B target/phase5-runner/run.py 420 winbio-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- winbio-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/winbio-runtime/winbio.dll` and
`target/winbio-runtime/i686/winbio.dll`. Standalone packages/lockfiles, Cargo
state, HOME/XDG/temp and staging stay below `target/`. The runner supplies
direct installed tools, seeded offline Cargo state, read-only host/source and
no network or automatic installation. Requires Rust with naked assembly,
matching MinGW tools/import libraries, bwrap and timeout. x64 uses installed
Windows GNU `core`; x86 `--build-std` uses installed Rust `library/core` and
`library/vendor`, subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor replacement. No downloads or installed-source/workspace-lock
edits. Standalone x86 may omit build-std only if matching Windows GNU core is
already installed; paired x86 requires the build-std opt-in below.

Every Wine invocation, including version/init/cleanup, must use the existing
mandatory sandbox: private target-local prefixes/HOME/XDG/temp/shm, read-only
host/source, private network and bounded processes. Cleanup attempts wineserver
**kill AND wait**, including after failure. The oracle fails closed below
**4 GiB** free before large writes. Preserve raw evidence; reject unsafe
ancestors, aliases and archive collisions; unlink private-prefix leaf aliases
before create-new. Trusted tools and no hostile concurrent path mutation are
assumed. Builtin mutations read-only overlay controlled copies on the **actual
installed DLL**, after kill/wait: a marked target copy alone may redirect to
unchanged installed bytes. No host DLL/registry writes or unsandboxed Wine.
x86 caller-SEH setup uses dlltool's **absolute target-local `--temp-prefix`**;
TMPDIR alone does not keep intermediates out of a read-only working directory.

## Observed integrated evidence

Retained logs inspected without rerunning builds, tests or Wine:

| Log below `target/phase5-runner/` | Observed result |
| --- | --- |
| [`winbio-live-x64-paired.log`](../../target/phase5-runner/winbio-live-x64-paired.log) | **1 passed**, 24 filtered, 86.12 s; first attempt |
| [`winbio-live-x86-paired.log`](../../target/phase5-runner/winbio-live-x86-paired.log) | **1 passed**, 24 filtered, 93.69 s; first attempt |
| [`winbio-host-integrated.log`](../../target/phase5-runner/winbio-host-integrated.log) | **463 passed**: 3 runtime + 23 oracle helpers + 433 xtask unit (including 16 winbio builder) + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`winbio-clippy-integrated.log`](../../target/phase5-runner/winbio-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`winbio-model-lib.log`](../../target/phase5-runner/winbio-model-lib.log) | Portable `--lib`: **4 passed**, not native ABI/SEH proof |
| [`winbio-model-contract.log`](../../target/phase5-runner/winbio-model-contract.log) | **FAILED**: 4 library tests passed, then legacy `export_inventory`: 0 passed / 1 failed, missing old fixture (below) |

Paired artifacts under `target/winbio-runtime-live-oracle/`:

- [x64 `paired-5-1797524914753254636/`](../../target/winbio-runtime-live-oracle/paired-5-1797524914753254636/)
- [x86 `paired-12-1797524917727893338/`](../../target/winbio-runtime-live-oracle/paired-12-1797524917727893338/)

Each retains `paired-summary.txt`, successful build invocation/status,
`fresh-candidate.dll`, `builtin/`, `native/`, `policy-reference/` and
`policy-native/`, with complete raw/expected outputs, strict negative controls
and kill/wait evidence. Both API lanes match twice against independent
source-derived stdout and complete normalized diagnostics (counts below), and
both 24-case matrices passed. Fresh candidates match current standalone outputs
byte-for-byte. Main ran **only the focused paired selection**, not a full
aggregate live suite; host helpers were tested separately. Both standalone
baselines and both paired runs passed first attempt: **no live failures,
confirmations, reruns or diagnostic filtering**.

The initial broader portable run failed
`x86_and_x86_64_images_have_the_same_complete_ordinal_inventory` because
`target/oracle/prefix/drive_c/windows/syswow64/winbio.dll` was missing. That
legacy fixture/test was not repaired, removed or made green by the later
4-pass `--lib` selection. The new native oracle uses installed Wine references
independently of `target/oracle`; its paired success is separate evidence, not
a legacy integration pass.

Independent [native PE/source review](../../target/phase5-runner/winbio-review-native-pe.log)
passed. [Retained-baseline replay](../../target/phase5-runner/winbio-review-retained-baselines.log)
passed **24 tests** (23 helpers + offline replay), with 2 live ignored;
[source/artifact/control-consumption review](../../target/phase5-runner/winbio-review-retained-consumption.log)
also passed. These are offline reviews, not additional live runs.

### Earlier standalone evidence

Historical counts/builds remain distinct from the integrated results:

| Log below `target/phase5-runner/` | Observed result |
| --- | --- |
| [`winbio-baseline-x64.log`](../../target/phase5-runner/winbio-baseline-x64.log) | **1 passed**, 24 filtered, 42.83 s; first attempt |
| [`winbio-baseline-x86.log`](../../target/phase5-runner/winbio-baseline-x86.log) | **1 passed**, 24 filtered, 44.26 s; first attempt |
| [`winbio-oracle-helpers.log`](../../target/phase5-runner/winbio-oracle-helpers.log) | **23 passed**, 2 live ignored, 0 failed |
| [`winbio-host-agent.log`](../../target/phase5-runner/winbio-host-agent.log) | **16 builder + 3 runtime passed**; 25 standalone-harness tests filtered |
| [`winbio-build-x64-agent.log`](../../target/phase5-runner/winbio-build-x64-agent.log), [`winbio-build-x86-agent.log`](../../target/phase5-runner/winbio-build-x86-agent.log) | First and repeated standalone builds passed; not live-native proof |
| [`winbio-pe-audit-agent.log`](../../target/phase5-runner/winbio-pe-audit-agent.log), [`winbio-final-agent.log`](../../target/phase5-runner/winbio-final-agent.log) | Exact 74 callable stubs, two imports, no resources, clear preference/checksum, 75 x64 unwind records; x86 relocations do not touch PIC stubs |
| [`winbio-evidence-audit.log`](../../target/phase5-runner/winbio-evidence-audit.log) | Retained source pins, complete baseline API/controls/policy/imports/cleanup audit passed; no new Wine |

[Standalone oracle validation](tests/README.md#safety-compilation-and-retained-evidence)
also records direct rustc `--test -D warnings`, strict Clippy and owned-file
formatting. Baseline artifacts:

- [x64 `baseline-2-1797524259494965511/`](../../target/winbio-runtime-live-oracle/baseline-2-1797524259494965511/)
- [x86 `baseline-2-1797524308344268878/`](../../target/winbio-runtime-live-oracle/baseline-2-1797524308344268878/)

Each retains ten source hashes, installed reference, compile/link/import audit,
independent expected trace, `builtin/` two full probes and unmarked reference
control, `policy-reference/` all 24 cases/fingerprints, invocation/status and
kill/wait evidence. **No baseline failures, confirmations or live reruns.**
The unchanged unmarked installed-reference control is not a fresh-runtime pass.

Every full probe/reference matches **3,422 stdout lines**, **446 x64 / 891
WoW64 stderr lines** including the checked path: **2,880 entry cases,
444 stub catches + 1 local positive SEH control, 148 retry cases**. Nested
caller SEH/guards remain automatic; only observation storage is static to avoid
x86 `_chkstk`. Retry hooks return twice then genuinely raise; noncontinuable
exceptions are never resumed. Both repeated stdout and diagnostic traces must
match. Paths are verified before normalization; only checked path and absolute
ASLR PCs are replaced, plus CRLF to LF. WoW64 retains **both dispatcher lines,
16-hex then 8-hex PC** per exception. Caller module/offset/messages/order/counts
remain exact. Unexpected diagnostics, including `safe_close()`, are never
filtered.

[Strict complete negatives](tests/README.md#strict-complete-negative-outputs)
require exit 91 and **entire source-derived stdout prefixes/full stderr**, not
substring acceptance. Preference-set/entry/export/payload mutations produce
0/78/1/1,041 stdout lines and 2/2/2/5 x64 or 2/2/2/7 x86 stderr lines. Check
exact reasons/newlines, canonical decimal `u32` last-error (raw value unspecified
for altered controls), `Xinbio.dll.WinBioNotifyPasswordChange` corruption and
complete payload assertion/dispatcher identities. Missing explicit native path
requires empty stdout and exactly
`winbio failure: ordinary LoadLibraryA (last-error=126)\n`: no fallback.
The probe's OS/CRT import allowlist excludes winbio/biometric backends.

## Native pairing reproduction and limits

`native_winbio_matches_wine` completed its own builtin API/policy, safely
archived old output, built a fresh DLL through `winbio-dll`, then completed
native API/policy and compared full stdout/normalized diagnostics. Bounded
focused reproduction commands (not executed for this documentation update):

```sh
python3 -B target/phase5-runner/run.py 900 winbio-doc-paired-x64 \
  MPF_WINBIO_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-winbio-runtime --test live_runtime_oracle \
  native_winbio_matches_wine -- --ignored --exact --nocapture
python3 -B target/phase5-runner/run.py 900 winbio-doc-paired-x86 \
  MPF_WINBIO_RUNTIME_LIVE=1 MPF_WINBIO_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_WINBIO_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-winbio-runtime --test live_runtime_oracle \
  native_winbio_matches_wine -- --ignored --exact --nocapture
```

The runner supplies direct installed `MPF_CARGO`; x64 is the default target.
Leave build-std unset for x64, which rejects that opt-in. See
[main-owned integration](tests/README.md#main-owned-fresh-native-integration).
No full aggregate live suite, native Windows, working biometrics, legacy
portable integration success or workspace-wide validation is claimed. This
proves the pinned source-defined stub/entry/loader contract only;
**Phase 5 remains incomplete**.
