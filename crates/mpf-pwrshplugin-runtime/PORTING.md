# Native `pwrshplugin.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/pwrshplugin/Makefile.in`](../../target/wine/dlls/pwrshplugin/Makefile.in),
[`pwrshplugin.spec`](../../target/wine/dlls/pwrshplugin/pwrshplugin.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c) and
[`stub.c`](../../target/wine/libs/winecrt0/stub.c). Generated metadata comes
from `include/common.ver`, `include/ntverp.h.in`, `include/verrsrc.h`,
`tools/makedep.c` and `tools/wrc/genres.c`. The independent oracle checks
[all 15 source hashes](tests/README.md#all-15-checked-sha-256-pins).

**Status:** focused builtin/fresh-native pairing passed on both architectures:
x64 first attempt, x86 unchanged confirmation after a strictly rejected extra
`safe_close()` diagnostic. Integrated host/model/Clippy checks passed. Both earlier
installed-reference baselines passed first attempt. These are focused paired
results, **not a full aggregate live-suite pass**; see the retained history below.

## Source-defined contract

This is **Wine-stub compatibility, not a PowerShell, CLR or WSMan backend**.
There is no module C implementation or logger. Absence of a module `.rc` does
not mean no resources: the Makefile/common.ver generate a version resource.
The [runtime](src/lib.rs) and [x64](pwrshplugin.def)/[x86](pwrshplugin-i686.def)
definitions expose twelve named unknown-signature raising **CODE** exports,
not data or forwarders. Ordinals follow the literal spec order:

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

Ordinal 1 raises like the others; it is **not a CLR/version service**. The
shared helper is **`libs/winecrt0/stub.c`**, not `dlls/ntdll/exception.c`:
imported `RaiseException(0x80000100, 1, 2, args)` in an endless retry loop,
not `RtlRaiseException` or a `FIXME` logger. Two `ULONG_PTR` payloads point to
persistent NUL-terminated `"pwrshplugin.dll"` and the exact function name.
Naked stubs retain argument-array/string pointers and reread the IAT each
retry if RaiseException returns. x64 reserves 56 bytes with SEH metadata;
x86 uses call/pop-relative module/function/IAT addressing and only volatile
scratch registers. No caller signature or argument cleanup is invented.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls(instance)` only for reason exactly 1 (process
attach), ignores its result and the reserved pointer, and always returns
TRUE (1). Attach preserves the backend's last-error; other reasons preserve
the incoming last-error. The [portable model](../mpf-pwrshplugin/src/lib.rs)
returns records instead of raising. Its constants/records and omitted ABI,
address and retry loop are model limitations, not native omissions or proof.

## Image, exact resource and preference policy

An ordinary **unmarked native DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit, executable
entry. The dependency-free `no_std` staticlib has no allocator, TLS, CRT startup
or logger. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loading/exception dispatch remain dependencies. No embedded
builtin PE, CLR or PowerShell implementation is linked. Whole-image validation
checks mappings, exports/imports/resources, stub instructions/payloads/retry,
any nonzero checksum and **13 complete x64 unwind records** (12 stubs + entry).

The source-owned [`pwrshplugin.rc`](pwrshplugin.rc) reproduces exactly one
neutral **RT_VERSION (16) / id 1 / language 0** leaf, **928 bytes**, identical
on both architectures. File/product version **6.3.9600.16384**, description
**Wine powershell plugin** (explicit override, not the module basename), company
**Microsoft Corporation**, internal/original filename **pwrshplugin.dll**,
product **Wine 11.22**, and the pinned Wine copyright text for 1993–2026.
Neutral leaf language is distinct from string-table **040904B0** and translation
**0409/04B0**. All 13 fixed DWORDs, eight strings/terminators, schema and padding
are exact; no metadata is masked. Independent payload SHA-256:
`6d8f34c01592c1e6011d1f2ef2ba0fa2284cd089066b44329dae7472e36c0734`.

The [builder](../../xtask/src/pwrshplugin_dll.rs) compiles the RC with matching
MinGW windres. After validating the entire COFF tree, relocation and windres
payload, it normalizes only three valueless container `wType` words **1 → 0**
and two container lengths: windres **766/730** → Wine WRC **768/732**, at
payload offsets 92/128. WRC includes existing final-string padding 858–859;
leaf lengths stay unchanged. Regressions require exactly six changed bytes,
offsets **92,93,96,128,132,864**. The entire result is validated again, including
all linked resource bytes. [Independent expectations](tests/data/resources.rs)
construct bytes from pinned sources, not the production RC/builder or a DLL.

The pinned Makefile has **no `--prefer-native`**. Positive images require Wine's
`DllCharacteristics` extension **0x10 CLEAR** at `e_lfanew + 0x5e`; the negative
control **sets only it**. Exact characteristics are **0x160 x64 / 0x140 x86**.
The builder rejects a set bit and atomically installs the identical validated
linked bytes: **no PE flag OR/clear or checksum normalization**. Resource-object
normalization above is separate. No Wine builtin signature is added.

The [24-case policy matrix](tests/README.md#full-24-case-real-policy-matrix)
toggles builtin bit × candidate bit × `default`, `n`, `n,b`, `b`, `b,n`, disabled.
Default consults the **builtin competitor's bit, not the candidate's**:
both-clear/default selects builtin (source-positive); builtin-set/default
selects native (artificial mutation). Candidate-bit toggles are negative
selection controls; explicit orders win and disabled is `pwrshplugin=`.
System-directory competition avoids app-local heuristics; the Microsoft-company
version resource also excludes the pinned no-version special case. Winner
proof requires mapped builtin classification/marker **and the actual raw
64-byte DOS-header FNV1a64 fingerprint**, not path alone. Both reference and
fresh-native matrices completed on each architecture, each with **10 native /
10 builtin / 4 disabled**; all 20 loaded winners compare full version bytes/queries.
The initial failed x86 native matrix remains a separate failed attempt below.

## Offline build and confinement

From `/home/neo/dev/mustum`, using the existing bounded target-only runner
(commands documented, not executed for this update):

```sh
python3 -B target/phase5-runner/run.py 420 pwrshplugin-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- pwrshplugin-dll --target x86_64-pc-windows-gnu
python3 -B target/phase5-runner/run.py 420 pwrshplugin-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- pwrshplugin-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/pwrshplugin-runtime/pwrshplugin.dll` and
`target/pwrshplugin-runtime/i686/pwrshplugin.dll`. Requires Rust with naked
assembly, matching MinGW tools/import libraries/windres, bwrap and timeout.
The runner supplies direct installed tools/seeded offline Cargo state,
read-only host/source and private network. Packages/lockfiles, caches,
HOME/XDG/temp and staging stay under `target/`. x64 uses installed Windows GNU
`core`; x86 `--build-std` uses installed Rust `library/core`/`library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and vendor replacement.
No downloads or installed-source/workspace-lock edits. Standalone x86 can omit
build-std only with matching Windows GNU core installed; paired x86 requires it.

Every Wine invocation, including init/version/kill/wait, must use the existing
mandatory sandbox: bounded processes, private target-local prefixes/HOME/XDG/
temp/shm, read-only host/source and private network. Cleanup attempts wineserver
**kill AND wait**, including after failure. Fail closed below **4 GiB** free
before large writes; reject unsafe ancestors, aliases and archive collisions;
unlink private-prefix leaf aliases before create-new. Builtin mutations overlay
the **actual installed DLL read-only** after kill/wait, not just a marked target
copy that may redirect to unchanged installed bytes. No host DLL/registry writes
or unsandboxed Wine. x86 caller-SEH setup gives dlltool an **absolute target-local
`--temp-prefix`**: TMPDIR alone does not keep intermediates out of read-only cwd.
Builder staging copies Cargo-owned archives to private inodes before atomic
installation; trusted tools/no hostile concurrent path mutation are assumed.

## Observed integrated evidence

Retained validation logs below `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`pwrshplugin-live-x64-paired.log`](../../target/phase5-runner/pwrshplugin-live-x64-paired.log) | **1 passed**, 26 filtered, 58.20 s; first attempt |
| [`pwrshplugin-live-x86-paired.log`](../../target/phase5-runner/pwrshplugin-live-x86-paired.log) | **FAILED: 0 passed / 1 failed**, 26 filtered, 52.66 s; native policy diagnostic below |
| [`pwrshplugin-live-x86-paired-confirm.log`](../../target/phase5-runner/pwrshplugin-live-x86-paired-confirm.log) | **1 passed**, 26 filtered, 62.76 s; unchanged confirmation |
| [`pwrshplugin-host-integrated.log`](../../target/phase5-runner/pwrshplugin-host-integrated.log) | **505 passed**: 3 runtime + 25 oracle helpers + 473 xtask unit + 4 CLI; 2 live ignored, 1 xtask test filtered |
| [`pwrshplugin-model-contract.log`](../../target/phase5-runner/pwrshplugin-model-contract.log) | Portable `--lib`: **7 passed**; not native ABI/resource/SEH proof |
| [`pwrshplugin-clippy-integrated.log`](../../target/phase5-runner/pwrshplugin-clippy-integrated.log) | Integrated xtask/runtime/model Clippy passed |
| [`phase5-six-dll-final-regression.log`](../../target/phase5-runner/phase5-six-dll-final-regression.log) | **633 passed** across six runtimes/oracle helpers and xtask; 12 live ignored, known hanging watch test excluded |
| [`phase5-six-model-final-regression.log`](../../target/phase5-runner/phase5-six-model-final-regression.log) | **28 passed** across the six portable model libraries |

Each successful focused pair completed builtin and fresh-native API/resource
lanes, strict negative controls, and **both complete 24-case policy matrices**.
Each full API trace matches **2,991 stdout / 74 x64 or 147 WoW64 stderr** lines;
resource probes match **31 stdout / 1 checked-path stderr**, including strict
wrong-handle/altered-version controls. Every loaded policy winner checks all
928 resource bytes/queries. Main selected only `native_pwrshplugin_matches_wine`;
helpers were tested separately, **not a full aggregate all-live selection**.

The initial x86 pair reached `policy-native/case-b1-n1-disabled`: the process
exited **0** and stdout matched, but stderr, required to be empty, contained:

```text
Assertion 'close_nointr(fd) != -EBADF' failed at src/basic/fd-util.c:67, function safe_close(). Aborting.
```

The strict validator rejected that extra line; the reported failure was
unexpected stderr, not a candidate API/resource mismatch. The log records artifact location
`target/pwrshplugin-runtime-live-oracle/paired-12-1797528547673451532/`, under
`policy-native/`. The unchanged full focused confirmation passed; the failed
attempt remains **failed**, not filtered, suppressed or relabeled. x64 pairing
and both earlier standalone baselines passed on their first attempts.

Independent [native PE/source review](../../target/phase5-runner/pwrshplugin-review-native-pe.log)
passed; [retained-baseline replay](../../target/phase5-runner/pwrshplugin-review-retained-baselines.log)
passed **26 tests** (25 helpers + offline replay), 2 live ignored; and
[resource/source/control-consumption review](../../target/phase5-runner/pwrshplugin-review-resource-consumption.log)
passed. The [final paired-artifact replay](../../target/phase5-runner/pwrshplugin-review-final-pairs.log)
also passed for both architectures. These are offline reviews, not additional
live pairing runs.

## Earlier standalone evidence

| Log below `target/phase5-runner/` | Observed result |
| --- | --- |
| [`pwrshplugin-baseline-x64.log`](../../target/phase5-runner/pwrshplugin-baseline-x64.log) | **1 passed**, 26 filtered, 49.41 s; first attempt |
| [`pwrshplugin-baseline-x86.log`](../../target/phase5-runner/pwrshplugin-baseline-x86.log) | **1 passed**, 26 filtered, 54.63 s; first attempt |
| [`pwrshplugin-oracle-helpers.log`](../../target/phase5-runner/pwrshplugin-oracle-helpers.log) | **25 passed**, 2 live ignored, 0 failed |
| [`pwrshplugin-host-agent.log`](../../target/phase5-runner/pwrshplugin-host-agent.log) | **19 builder + 3 runtime passed**; 25 standalone-harness tests filtered |
| [`pwrshplugin-build-x64-agent.log`](../../target/phase5-runner/pwrshplugin-build-x64-agent.log), [`pwrshplugin-build-x86-agent.log`](../../target/phase5-runner/pwrshplugin-build-x86-agent.log) | First and repeated standalone builds passed; not live candidate proof |
| [`pwrshplugin-pe-audit-agent.log`](../../target/phase5-runner/pwrshplugin-pe-audit-agent.log), [`pwrshplugin-final-agent.log`](../../target/phase5-runner/pwrshplugin-final-agent.log) | Twelve callable stubs, two imports, exact resource, preference clear/checksum |
| [`pwrshplugin-evidence-audit.log`](../../target/phase5-runner/pwrshplugin-evidence-audit.log) | Source/inventory/full resource/controls/policy/imports/confinement/cleanup audit passed; no new Wine |

At this earlier standalone stage there were no live/helper failures or
confirmation runs; the later integrated x86 failure is recorded above. Earlier
[`pwrshplugin-generate-agent.log`](../../target/phase5-runner/pwrshplugin-generate-agent.log)
records a preparation/format-resolution failure before the builder file existed;
later host/build checks passed. This was not a live/test failure.
[Standalone oracle validation](tests/README.md#safety-compile-details-and-evidence)
also records direct rustc `--test -D warnings`, strict Clippy and owned formatting;
these historical checks are separate from the integrated results above.

Recorded standalone baseline artifact locations:

- [x64 `baseline-2-1797527900280850190/`](../../target/pwrshplugin-runtime-live-oracle/baseline-2-1797527900280850190/)
- [x86 `baseline-2-1797527901102254257/`](../../target/pwrshplugin-runtime-live-oracle/baseline-2-1797527901102254257/)

Each retains 15 source pins, installed reference, compile/link/import audit,
independent expected traces, raw/normalized probes/controls, all policy cases/
fingerprints, invocations/status and cleanup. Audit found **7 API + 26 policy
kill/wait pairs per architecture**, 66 total, for these baselines only.

Each repeated full API probe and unmarked-reference control matches **2,991
stdout / 74 x64 or 147 WoW64 stderr lines**, including checked module path:
**2,880 entry cases, 72 stub catches + 1 local SEH control, 24 retries**. Automatic
nested caller SEH/guards remain intact; only observation storage is static.
Retry hooks return twice, then genuinely raise; noncontinuable exceptions are
not resumed. Only verified module path and absolute ASLR PC are normalized,
plus CRLF → LF. WoW64 retains both dispatcher lines, **16-hex then 8-hex PC**
per exception; caller offsets/messages/order/count remain exact. Unexpected
`safe_close()` or other diagnostics are never filtered.

[Resource probes](tests/README.md#independently-constructed-exact-version-resource)
each match **31 stdout / 1 checked-path stderr**, **12 full payload/query
observations**, **9 loads / 9 unloads**: ordinary/datafile/image-resource modes,
handle tags 0/1/2, registration/refcounts, retained usability, unload/reload.
A/W enumeration/find/size/load/lock/free and guarded `VerQueryValueW` check all
bytes, fixed fields, translation and eight strings. OS `version.dll` supplies
the dynamically loaded query API, not a runtime import or PowerShell backend.

[Strict negatives](tests/README.md#complete-negative-outputs-and-consumed-mutations)
require exit 91, **entire expected stdout prefixes and full stderr**, not
substrings. They cover preference-set, entry, ordinal-one name, stub identity
`Xwrshplugin.dll`, wrong resource handle and altered version. `Wine powershell
plugin` → `Xine powershell plugin` must appear in all 12 leaves/queries (31/1
lines); unchanged expectations and positive query mode reject it. Wrong-handle
rejects before printing payload bytes. Exact reasons/newlines and canonical
decimal `u32` last-error are retained; unspecified assertion last-errors are
not invented. Missing explicit native path requires empty stdout and exactly
`pwrshplugin failure: ordinary LoadLibraryA (last-error=126)\n`: **no fallback**.

## Native pairing reproduction and limits

`native_pwrshplugin_matches_wine` completed its own builtin API/resources/policy,
archived previous output, built a fresh candidate, ran native API/resources/
policy and compared full stdout/normalized stderr. Select only that test;
bounded reproduction commands (not executed for this update):

```sh
python3 -B target/phase5-runner/run.py 900 pwrshplugin-doc-paired-x64 \
  MPF_PWRSHPLUGIN_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-pwrshplugin-runtime --test live_runtime_oracle \
  native_pwrshplugin_matches_wine -- --ignored --exact --nocapture
python3 -B target/phase5-runner/run.py 900 pwrshplugin-doc-paired-x86 \
  MPF_PWRSHPLUGIN_RUNTIME_LIVE=1 MPF_PWRSHPLUGIN_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_PWRSHPLUGIN_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-pwrshplugin-runtime --test live_runtime_oracle \
  native_pwrshplugin_matches_wine -- --ignored --exact --nocapture
```

The runner supplies direct installed `MPF_CARGO`; x64 is default and rejects
build-std opt-in, so leave that variable unset there. The focused paired test
includes **both complete 24-case matrices**. No full aggregate live suite,
legacy portable live success, native Windows, real CLR/PowerShell functionality
or workspace-wide validation is claimed.
This covers only the pinned source-defined stub/entry/resource/loader contract;
**Phase 5 remains incomplete**.
