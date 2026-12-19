# Native `d3d8thk.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/d3d8thk/Makefile.in`](../../target/wine/dlls/d3d8thk/Makefile.in),
[`d3d8thk.spec`](../../target/wine/dlls/d3d8thk/d3d8thk.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c),
[`stub.c`](../../target/wine/libs/winecrt0/stub.c), and
[`tools/winebuild/import.c`](../../target/wine/tools/winebuild/import.c). Generated
metadata comes from `include/common.ver`, `include/ntverp.h.in`,
`include/verrsrc.h`, `tools/makedep.c` and `tools/wrc/genres.c`. The independent
oracle checks [all 15 source hashes](tests/README.md#all-15-checked-sha-256-pins).

**Status:** focused builtin/fresh-native pairing passed on both architectures.
x64 passed on the first attempt. The first x86 attempt strictly rejected an
extra Wine `safe_close()` diagnostic in a reference-policy case; the unchanged
full confirmation passed. Integrated host/builder/model/Clippy checks, the
eight-DLL regression, and an independent retained-artifact audit passed.
These are focused paired results, **not a full aggregate live-suite pass**.

## Source-defined contract

This is **Wine-stub compatibility, not a Direct3D/DirectDraw thunk implementation**.
There is no module C implementation, logger or backend. The [runtime](src/lib.rs)
and [x64](d3d8thk.def)/[x86](d3d8thk-i686.def) definitions expose **56 named
unknown-signature raising CODE exports**, automatic ordinals **1–56** in literal
spec order. There are no NONAME exports, forwarders, data exports or exported
entry point. The PE name table is sorted independently of ordinal assignment.

The shared helper is **`libs/winecrt0/stub.c`**: imported
`RaiseException(0x80000100, 1, 2, args)` in an endless retry loop. Both
`ULONG_PTR` payloads point to persistent NUL-terminated `"d3d8thk.dll"` and the
exact export name. Naked stubs preserve those pointers and reread the IAT on
every retry. x64 reserves 56 bytes with SEH metadata; x86 uses call/pop-relative
addressing and only volatile scratch registers. No caller signature or argument
cleanup is invented.

The distinct, nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry
calls `DisableThreadLibraryCalls(instance)` only for reason exactly 1, ignores
its result and the reserved pointer, and always returns TRUE (1). Attach
preserves the backend's last-error; other reasons preserve the incoming
last-error. The [portable model](../mpf-d3d8thk/src/lib.rs) returns records
instead of raising; its omissions are not native-runtime omissions or proof.

## Image, exact resource and preference policy

An ordinary **unmarked native DLL**: section/file alignment **4096/512**, console
subsystem 6.0, OS 4.0, PE DLL bit and executable entry. The dependency-free
`no_std` staticlib has no allocator, TLS, CRT startup or logger. Imports are
exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`. Whole-image
validation covers mappings, exports/imports/resources, stub
instructions/payloads/retry, checksums and **57 complete x64 unwind records**
(56 stubs plus entry).

The source-owned [`d3d8thk.rc`](d3d8thk.rc) reproduces exactly one neutral
**RT_VERSION (16) / id 1 / language 0** leaf, **884 bytes**, identical on both
architectures. File/product version is **5.3.2600.5512**, description
**Wine d3d8thk**, company **Microsoft Corporation**, internal/original filename
**d3d8thk.dll**, product **Wine 11.22**, with the pinned 1993–2026 Wine
copyright. Neutral leaf language is distinct from string-table **040904B0** and
translation **0409/04B0**. All fixed fields, strings, schema and padding are
exact. Independent payload SHA-256:
`3879eebb796c43a0541564a0a66067f5dc52e37b07c8b3e4deb459facc16c05a`.

The [builder](../../xtask/src/d3d8thk_dll.rs) compiles the RC with matching
MinGW windres and validates the complete COFF tree/relocation/payload. It then
changes only three valueless container type words **1 → 0**, at payload offsets
**96, 132, 820**. Every child is already DWORD-aligned, so no container length
changes. The full result is validated again, including all linked resource
bytes. Independent [expectations](tests/data/resources.rs) construct the payload
from pinned sources.

The pinned Makefile has **no `--prefer-native`**. Exact characteristics are
**0x160 x64 / 0x140 x86**, with Wine's **0x10** extension CLEAR. The builder
rejects a set bit and atomically installs the identical validated linked bytes:
no PE flag or checksum normalization. No builtin signature is added.

The [24-case policy matrix](tests/README.md#full-24-case-real-policy-matrix)
toggles builtin bit × candidate bit × `default`, `n`, `n,b`, `b`, `b,n`, disabled.
Default consults the **builtin competitor's bit**: source builtin-clear selects
builtin; artificial builtin-set selects native. Candidate-bit toggles do not
control default selection. Explicit orders win; disabled is `d3d8thk=`. Winner
proof requires mapped builtin classification/marker **and actual raw 64-byte
DOS-header FNV1a64 fingerprint**. Each successful reference/native matrix
observed **10 native / 10 builtin / 4 disabled**; all 20 loaded winners compare
complete version bytes and queries.

## Offline build and confinement

```sh
python3 target/phase5-runner/run.py 600 d3d8thk-build-x64 -- \
  cargo run --locked --offline -j 2 -p xtask -- \
  d3d8thk-dll --target x86_64-pc-windows-gnu
python3 target/phase5-runner/run.py 900 d3d8thk-build-x86 -- \
  cargo run --locked --offline -j 2 -p xtask -- \
  d3d8thk-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/d3d8thk-runtime/d3d8thk.dll` and
`target/d3d8thk-runtime/i686/d3d8thk.dll`. Packages/lockfiles, caches, HOME/XDG/
temp and staging stay below `target/`. The runner supplies direct installed
tools and seeded offline Cargo state, read-only host/source and no network. x64
uses installed Windows GNU `core`; x86 `--build-std` uses installed Rust sources
offline.

Every Wine invocation, including version/init/kill/wait, uses the mandatory
bubblewrap sandbox: bounded processes, private target-local prefixes/HOME/XDG/
temp/shm, read-only host/source, private network, cleared environment and null
stdin. Cleanup attempts wineserver **kill AND wait**, including after failure.
The harness fails closed below **4 GiB** free, rejects unsafe
ancestors/aliases/archive collisions, and unlinks private-prefix leaf aliases
before create-new. Builtin mutations overlay controlled copies read-only on the
**actual installed DLL** after kill/wait. x86 caller-SEH setup uses dlltool's
absolute target-local `--temp-prefix`.

## Observed evidence

Logs below `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`d3d8thk-host-integrated.log`](../../target/phase5-runner/d3d8thk-host-integrated.log) | **569 passed**: 3 runtime + 25 oracle helpers + 513 xtask unit + 4 CLI + 24 portable tests; 2 live ignored, known hanging watch test excluded |
| [`d3d8thk-clippy-integrated.log`](../../target/phase5-runner/d3d8thk-clippy-integrated.log) | Integrated xtask/runtime/model strict Clippy passed |
| [`d3d8thk-build-x64.log`](../../target/phase5-runner/d3d8thk-build-x64.log), [`d3d8thk-build-x86.log`](../../target/phase5-runner/d3d8thk-build-x86.log) | Offline native builds passed |
| [`d3d8thk-live-x64-paired.log`](../../target/phase5-runner/d3d8thk-live-x64-paired.log) | **1 passed**, 26 filtered, 54.52 s |
| [`d3d8thk-live-x86-paired.log`](../../target/phase5-runner/d3d8thk-live-x86-paired.log) | **FAILED**: extra `safe_close()` stderr at reference policy `case-b1-n0-n_b` |
| [`d3d8thk-live-x86-paired-confirm.log`](../../target/phase5-runner/d3d8thk-live-x86-paired-confirm.log) | **1 passed**, 26 filtered, 60.62 s; unchanged confirmation |
| [`d3d8thk-evidence-audit.log`](../../target/phase5-runner/d3d8thk-evidence-audit.log) | Independent retained-artifact audit passed: **22,449 checks, 0 failures** |
| [`d3d8thk-eight-dll-final-regression.log`](../../target/phase5-runner/d3d8thk-eight-dll-final-regression.log) | **730 passed** across eight runtimes/oracle helpers and xtask; 16 live ignored, known hanging watch test excluded |
| [`d3d8thk-eight-model-final-regression.log`](../../target/phase5-runner/d3d8thk-eight-model-final-regression.log) | **34 passed** across eight portable `--lib` targets |

Successful artifacts:

- x64: `target/d3d8thk-oracle-work/paired-5-1797666750887522186/`
- x86: `target/d3d8thk-oracle-work/paired-5-1797666839768694548/`
- retained failed x86: `target/d3d8thk-oracle-work/paired-5-1797666807823669019/`

Each successful pair completed builtin and fresh-native API/resource lanes,
strict negative controls, and both complete policy matrices. Each API lane
matched twice against **3,299 stdout lines** and **338 x64 / 675 WoW64 normalized
stderr lines** (one loaded-path line plus 337/674 dispatcher lines). The complete
trace covers **2,880 entry cases, 336 stub calls, 337 catches including one local
control, 112 retries**, loader attach/thread-notification behavior, resource
observations and load/unload lifecycles. Resource probes match **31 stdout / one
checked-path stderr**, with 12 full payload observations and normal/datafile/
image-resource lifecycles. Wrong-handle, altered-version, altered-preference,
entry, export and payload controls require complete exact output; missing native
requires empty stdout and error 126.

The independent audit rechecked repeated traces, all **96 policy cases across
both architectures**, exact policy stderr, candidate identity, exports/imports,
57 candidate x64 unwind records, and **200 sandboxed Wine/wineserver invocations
per successful pair**, with 60 kill/wait pairs each. The failed x86 attempt
remains separate and was never filtered, suppressed or relabeled. Main selected
only `native_d3d8thk_matches_wine`; helpers were tested separately.

The portable legacy `live_oracle_raises_the_expected_stub_for_every_named_export`
returned early because `target/oracle` is absent; it is not counted as live
proof. The independent installed-Wine oracle does not use that fixture.

The mapping moves from `partial` to `ported` for this **stub/entry/resource/
loader-policy contract**, not functional Direct3D or DirectDraw thunks. Phase 5
and other DLLs remain incomplete.
