# Native `xpsprint.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
[`dlls/xpsprint/Makefile.in`](../../target/wine/dlls/xpsprint/Makefile.in),
[`xpsprint.spec`](../../target/wine/dlls/xpsprint/xpsprint.spec), shared
[`libs/winecrt0/dll_main.c`](../../target/wine/libs/winecrt0/dll_main.c),
[`stub.c`](../../target/wine/libs/winecrt0/stub.c), and
[`tools/winebuild/import.c`](../../target/wine/tools/winebuild/import.c). Generated
metadata comes from `include/common.ver`, `include/ntverp.h.in`,
`include/verrsrc.h`, `tools/makedep.c` and `tools/wrc/genres.c`. The independent
oracle checks [all 16 source hashes](tests/README.md#all-16-checked-sha-256-pins).

**Status:** focused builtin/fresh-native pairing passed on both architectures.
The first x64 attempt and first two x86 attempts strictly rejected intermittent
Wine `safe_close()` diagnostics; unchanged full confirmations passed. Integrated
host/builder/model/Clippy checks and an independent retained-artifact audit passed.
These are focused paired results, **not a full aggregate live-suite pass**.

## Source-defined contract

This is **Wine-stub compatibility, not an XPS print implementation**. There is no
module C implementation, logger or print backend. The Makefile requests
`--prefer-native` and version `7,0,6002,18363`; absence of a module `.rc` does not
mean absence of resources. The [runtime](src/lib.rs) and
[x64](xpsprint.def)/[x86](xpsprint-i686.def) definitions expose five unknown-signature
raising **CODE** exports, not data or forwarders:

| Ordinal | PE name | ExceptionInformation[1] |
| --- | --- | --- |
| 3 | **NONAME** | literal integer `3` |
| 4 | `DllMain` | pointer to persistent `"DllMain\0"` |
| 5 | **NONAME** | literal integer `5` |
| 6 | `StartXpsPrintJob1` | pointer to persistent name |
| 7 | `StartXpsPrintJob` | pointer to persistent name |

The literal spec order is ordinal-only `@3`, `@5`, then automatic named exports.
The PE export base is 3, with five function slots and three sorted names. Looking
up a named export by ordinal does not change its payload into an integer. Ordinal-only
payloads are never dereferenced by the oracle, including negative controls.

The shared helper is **`libs/winecrt0/stub.c`**, not `dlls/ntdll/exception.c`:
imported `RaiseException(0x80000100, 1, 2, args)` in an endless retry loop. `args[0]`
is a persistent `"xpsprint.dll"` pointer; `args[1]` is the name pointer or literal
ordinal above. Naked stubs preserve payloads and reread the IAT on every retry.
x64 reserves 56 bytes with SEH metadata; x86 uses call/pop-relative addressing and
only volatile scratch registers. No caller signature or argument cleanup is invented.

**Exported `DllMain @4` raises like every other stub. It is distinct from the
successful, nonexported loader entry.** That default `BOOL WINAPI(HINSTANCE, DWORD,
void *)` entry calls `DisableThreadLibraryCalls(instance)` only for reason exactly
1, ignores its result and the reserved pointer, and always returns TRUE (1). Attach
preserves the backend's last-error; other reasons preserve the incoming last-error.
The [portable model](../mpf-xpsprint/src/lib.rs) returns records instead of raising;
its omissions are not native-runtime omissions or proof.

## Image, exact resource and preference policy

An ordinary **unmarked native DLL**: section/file alignment **4096/512**, console
subsystem 6.0, OS 4.0, PE DLL bit and executable entry. The dependency-free `no_std`
staticlib has no allocator, TLS, CRT startup or logger. Imports are exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`. No builtin PE or XPS implementation
is linked. Whole-image validation covers mappings, exports/imports/resources, stub
instructions/payloads/retry, checksums and **six complete x64 unwind records** (five
stubs plus entry).

The source-owned [`xpsprint.rc`](xpsprint.rc) reproduces exactly one neutral
**RT_VERSION (16) / id 1 / language 0** leaf, **912 bytes**, identical on both
architectures. File/product version is **7.0.6002.18363**, description
**Wine XPS Print dll**, company **Microsoft Corporation**, internal/original filename
**xpsprint.dll**, product **Wine 11.22**, with the pinned 1993–2026 Wine copyright.
Neutral leaf language is distinct from string-table **040904B0** and translation
**0409/04B0**. All fixed fields, strings, schema and padding are exact. Independent
payload SHA-256:
`95b4e494bd8a1ee950740e64b3610314069af4fbf9889c475804b196f7855cc6`.

The [builder](../../xtask/src/xpsprint_dll.rs) compiles the RC with matching MinGW
windres, validates the complete COFF tree/relocation/payload, then changes exactly
**five bytes** at payload offsets **92, 96, 128, 132, 848**: three valueless container
types `1 → 0`, and two lengths, windres **750/714 → Wine WRC 752/716**. WRC includes
existing final-string alignment in container lengths; leaf lengths stay unchanged.
The full result is validated again, including all linked resource bytes. Independent
[expectations](tests/data/resources.rs) construct the payload from pinned sources.

Linking starts with exact bit-clear characteristics **0x160 x64 / 0x140 x86**. Only
after full validation does the builder set Wine's **0x10** prefer-native extension at
`e_lfanew + 0x5e`, recompute a present nonzero checksum (leave zero zero), and validate
again. Final characteristics are **0x170 x64 / 0x150 x86**. The positive control
requires the bit SET; its negative mutation clears only it. No builtin signature is
added and accepted normalized bytes are installed atomically.

The [24-case policy matrix](tests/README.md#full-24-case-real-policy-matrix) toggles
builtin bit × candidate bit × `default`, `n`, `n,b`, `b`, `b,n`, disabled. Default
consults the **builtin competitor's bit**: source builtin-set selects native;
builtin-clear selects builtin. Candidate-bit toggles do not control default selection.
Explicit orders win; disabled is `xpsprint=`. Winner proof requires mapped
builtin classification/marker **and actual raw 64-byte DOS-header FNV1a64 fingerprint**.
Each successful reference/native matrix observed **10 native / 10 builtin / 4 disabled**;
all 20 loaded winners compare complete version bytes and queries.

## Offline build and confinement

```sh
python3 target/phase5-runner/run.py 600 xpsprint-build-x64 -- \
  cargo run --locked --offline -j 2 -p xtask -- \
  xpsprint-dll --target x86_64-pc-windows-gnu
python3 target/phase5-runner/run.py 900 xpsprint-build-x86 -- \
  cargo run --locked --offline -j 2 -p xtask -- \
  xpsprint-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/xpsprint-runtime/xpsprint.dll` and
`target/xpsprint-runtime/i686/xpsprint.dll`. Packages/lockfiles, caches, HOME/XDG/temp
and staging stay below `target/`. The runner supplies direct installed tools and
seeded offline Cargo state, read-only host/source and no network. x64 uses installed
Windows GNU `core`; x86 `--build-std` uses installed Rust sources offline.

Every Wine invocation, including version/init/kill/wait, uses the mandatory bubblewrap
sandbox: bounded processes, private target-local prefixes/HOME/XDG/temp/shm, read-only
host/source, private network, cleared environment and null stdin. Cleanup attempts
wineserver **kill AND wait**, including after failure. The harness fails closed below
**4 GiB** free, rejects unsafe ancestors/aliases/archive collisions, and unlinks
private-prefix leaf aliases before create-new. Builtin mutations overlay controlled
copies read-only on the **actual installed DLL** after kill/wait. x86 caller-SEH setup
uses dlltool's absolute target-local `--temp-prefix`.

## Observed evidence

Logs below `target/phase5-runner/`:

| Log | Observed result |
| --- | --- |
| [`xpsprint-host-integrated.log`](../../target/phase5-runner/xpsprint-host-integrated.log) | Legacy `all_exports_match_live_wine_probes` **failed** because `target/oracle/wine-build/wine` is absent; retained, not removed or claimed green |
| [`xpsprint-host-integrated-independent.log`](../../target/phase5-runner/xpsprint-host-integrated-independent.log) | **536 passed**: 4 runtime + 25 oracle helpers + 493 xtask unit + 4 CLI + 10 portable tests; 2 live ignored, legacy fixture test and known hanging watch test excluded |
| [`xpsprint-clippy-integrated.log`](../../target/phase5-runner/xpsprint-clippy-integrated.log) | Integrated xtask/runtime/model strict Clippy passed |
| [`xpsprint-build-x64.log`](../../target/phase5-runner/xpsprint-build-x64.log), [`xpsprint-build-x86.log`](../../target/phase5-runner/xpsprint-build-x86.log) | Offline native builds passed |
| [`xpsprint-live-x64-paired.log`](../../target/phase5-runner/xpsprint-live-x64-paired.log) | **FAILED**: extra `safe_close()` stderr at native policy `case-b1-n1-disabled` |
| [`xpsprint-live-x64-paired-confirm.log`](../../target/phase5-runner/xpsprint-live-x64-paired-confirm.log) | **1 passed**, 26 filtered, 72.14 s; unchanged confirmation |
| [`xpsprint-live-x86-paired.log`](../../target/phase5-runner/xpsprint-live-x86-paired.log) | **FAILED**: extra diagnostic at `case-b1-n0-n_b` |
| [`xpsprint-live-x86-paired-confirm.log`](../../target/phase5-runner/xpsprint-live-x86-paired-confirm.log) | **FAILED**: extra diagnostic at `case-b1-n0-default` |
| [`xpsprint-live-x86-paired-confirm2.log`](../../target/phase5-runner/xpsprint-live-x86-paired-confirm2.log) | **1 passed**, 26 filtered, 85.52 s; second unchanged confirmation |
| [`xpsprint-evidence-audit.log`](../../target/phase5-runner/xpsprint-evidence-audit.log) | Independent retained-artifact audit passed |
| [`xpsprint-seven-dll-final-regression.log`](../../target/phase5-runner/xpsprint-seven-dll-final-regression.log) | **682 passed** across seven runtimes/oracle helpers and xtask; 14 live ignored, known hanging watch test excluded |
| [`xpsprint-seven-model-final-regression.log`](../../target/phase5-runner/xpsprint-seven-model-final-regression.log) | **28 passed** across seven portable `--lib` targets; `xpsprint` has no lib-unit tests, its 10 integration/model tests are included in the 536 host total |

Successful artifacts:

- x64: `target/xpsprint-runtime-live-oracle/paired-5-1797665147475988770/`
- x86: `target/xpsprint-runtime-live-oracle/paired-5-1797665363822351600/`

Each successful pair completed builtin and fresh-native API/resource lanes, strict
negative controls, and both complete policy matrices. Each API lane matched twice
against **2,940 stdout lines** and **30 x64 / 59 WoW64 normalized stderr lines**.
The complete trace covers **2,880 entry cases, 26 stub calls, 29 catches including
three local controls, eight retries**, loader attach/thread-notification behavior,
resource observations and load/unload lifecycles. Resource probes match **31 stdout /
one checked-path stderr**, with 12 full payload observations and normal/datafile/
image-resource lifecycles. Wrong-handle, altered-version, altered-preference,
entry, export and payload controls require complete exact output; missing native
requires empty stdout and error 126.

The independent audit rechecked repeated traces, all **96 policy cases across both
architectures**, exact policy stderr, candidate identity, 206 sandboxed Wine/wineserver
invocations per successful pair, and kill/wait evidence. The three failed attempts
remain separate and were never filtered, suppressed or relabeled as passes. Main
selected only `native_xpsprint_matches_wine`; helpers were tested separately.

The mapping moves from `partial` to `ported` for this **stub/entry/resource/loader-policy
contract**, not functional XPS printing. Phase 5 and other DLLs remain incomplete.
