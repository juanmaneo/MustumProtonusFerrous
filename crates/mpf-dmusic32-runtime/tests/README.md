# dmusic32 native differential oracle

The ignored live test compares independently specified expectations against both
Wine 11.22's real builtin and a freshly built native DLL. The runtime crate and
`cargo xtask dmusic32-dll` builder are required for the candidate, but the host
harness can also be compiled directly with `rustc --test` before they exist.
The builtin run is still attempted if the candidate build fails; a stale DLL is
never substituted for a failed build.

Prerequisites: Linux, working unprivileged bwrap/user namespaces, `/usr/bin/timeout`,
Wine and winebuild 11.22, both MinGW toolchains, a direct installed Cargo/Rustc,
and an offline Cargo cache at `target/version-runtime-live-runner/cargo-home`.
Set `MPF_CARGO` to the absolute installed Cargo executable if `CARGO` was not
set at harness compile time. `MPF_WINE`, `MPF_WINESERVER`, and `MPF_WINEBUILD`
may override executable paths. Both lanes use fresh win64/new-WoW64 prefixes.
Every subprocess uses bwrap, a clear environment, read-only host and repository
except `target/`, masked `/run`, target-backed `/tmp` and `/dev/shm`, a private
network, a timeout, and the actual repository as `PWD`. Each initialized Wine
session attempts **both** bounded `wineserver -k` and `-w`, even on failure.
This assumes trusted tools and no adversarial concurrent path replacement.

Download only the four files below (not a full checkout). The harness checks
SHA-256, exact spec contents, Wine's default `DllMain` source, and the installed
winebuild's generated definition:

```sh
mkdir -p target/wine/dlls/dmusic32 target/wine/libs/winecrt0
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dmusic32/dmusic32.spec -o target/wine/dlls/dmusic32/dmusic32.spec
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dmusic32/dmusic32_main.c -o target/wine/dlls/dmusic32/dmusic32_main.c
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dmusic32/Makefile.in -o target/wine/dlls/dmusic32/Makefile.in
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/libs/winecrt0/dll_main.c -o target/wine/libs/winecrt0/dll_main.c
```

Example foreground runs from the repository root (use direct installed compiler
paths, and keep their cache and temporary state under `target/`):

```sh
mkdir -p target/dmusic32-host/home target/dmusic32-host/tmp
CARGO_MANIFEST_DIR="$PWD/crates/mpf-dmusic32-runtime" \
CARGO=/absolute/path/to/installed/cargo HOME="$PWD/target/dmusic32-host/home" \
TMPDIR="$PWD/target/dmusic32-host/tmp" \
/absolute/path/to/installed/rustc --edition=2021 --test \
  crates/mpf-dmusic32-runtime/tests/live_runtime_oracle.rs -o target/dmusic32-oracle

target/dmusic32-oracle --nocapture
MPF_DMUSIC32_RUNTIME_LIVE=1 target/dmusic32-oracle --ignored --nocapture
MPF_DMUSIC32_RUNTIME_LIVE=1 MPF_DMUSIC32_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_DMUSIC32_RUNTIME_BUILD_STD=1 target/dmusic32-oracle --ignored --nocapture
```

The builder is invoked offline/locked as `cargo run -p xtask -- dmusic32-dll`
(default x64), or with `--target i686-pc-windows-gnu --build-std`. Commands,
statuses, source hashes, generated definitions, PE dumps, full traces, loader
paths and cleanup logs are retained under `target/dmusic32-runtime-live-oracle/`.
The builtin prefix image must be byte-identical to the installed architecture's
Wine image and carry its builtin marker; the native snapshot must not carry that
marker and is loaded by its absolute path with `WINEDLLOVERRIDES=dmusic32=n`.
The probe does not link against dmusic32.

The version test enumerates every `RT_VERSION` name and language from the loaded
module, retrieves each complete `SizeofResource` byte sequence, and parses the
`VS_VERSION_INFO` tree without a predefined list of string or translation
fields. It compares the dynamically observed builtin and candidate resource IDs,
semantics (including all fixed-file-info fields, text, binary values and child
blocks), and exact bytes, including padding. An absent builtin is an error;
matching empty sets cannot pass. A separately built native DLL with no version
resource must produce exactly `versions count=0` in each Wine session. The
builtin-derived expected trace, both full hex traces, decoded semantic trees,
negative-control logs and comparison result are retained with the artifacts.
No optional version string or translation is assumed absent or hardcoded.

The entry test loads the exact same requested image in a **separate process for
one case**, validates its PE `AddressOfEntryPoint` is in an executable section,
and locates the unique named `kernel32!DisableThreadLibraryCalls` IAT slot. It
requires the slot to resolve to the real function, then temporarily replaces it
with a recording hook. The hook has a direct positive control; the test verifies
the original slot value and page protection are restored. Each call passes the
actual loaded module and invokes the PE entry with the DllMain ABI. It checks
both hook return values independently of two reserved-pointer values, for
reasons `0`, `1`, `2`, `3`, `4`, `0x7fffffff`, `0x80000000`, and `0xffffffff`.
It requires TRUE for every case and exactly one correctly parameterized hook
call only for process attach; on x86 it also measures stack balance.

Wine's builtin PE entry is a CRT wrapper, not the unexported default `DllMain`:
its attach and detach paths also traverse constructor/destructor lists. To
avoid re-entering those paths inside the normal lifecycle process, each synthetic
case restores its hook, flushes its observation, and terminates its disposable
process without a second unload or detach. The separate baseline probe performs
the real repeat-load, thread, free and reload checks normally. These synthetic
calls demonstrate the actual PE entry path for the tested reasons; they do not
intercept the loader's original process-attach invocation. Failures to find,
patch, or restore the import are test failures, not skipped builtin results.

## Recorded validation (2026-12-16)

- Host: 10 passed, 1 live test ignored; the host tests include an actual bwrap
  mount, target-backed `/tmp` and `/dev/shm`, environment and network proof.
- x64: passed; `target/dmusic32-runtime-live-oracle/x86_64-pc-windows-gnu-1408601/`.
- x86: passed; `target/dmusic32-runtime-live-oracle/i686-pc-windows-gnu-1409198/`.
- Each builtin and candidate trace has 25 independently checked rows: exact PE
  export shape/name/ordinal checks and nine missing-name/ordinal lookups; 20
  calls with S_OK, two alternating unchanged last-error sentinels, guarded and
  aliased writable memory, null, invalid, inaccessible and read-only pointers;
  loader repeat/free/reload and thread attach/detach checks. On x86 every export
  call checks stack balance, with a cdecl negative control measured at 12 bytes.
  x64 has no stdcall stack-pop distinction.
- Each DLL additionally passed 32 isolated PE entry cases (8 reasons × 2 hook
  returns × 2 reserved values), matching the independently expected trace on
  both architectures. Only the four process-attach cases invoked the hook;
  all 32 returned TRUE and restored the IAT value and protection. Each case
  also proved its loaded path and its direct hook positive control. Baseline
  and entry traces were independently checked and matched between DLLs.
- Each live DLL additionally yielded one dynamically enumerated version-resource
  row and one count row. In both lanes, Wine and the candidate had one resource
  (`i0001`, language `0000`, 908 bytes); the complete semantic tree and all 908
  bytes matched. Each of the four no-resource controls produced one expected
  zero-count row. These observed values are not hardcoded as expectations.
- Wine's pinned spec declares ordinal 1 `CreateCDirectMusicEmulatePort` with
  three pointers and ordinal 2 `EnumLegacyDevices` with two, both stdcall.
  Winebuild generates i686 implementation aliases decorated `@12` and `@8`;
  the actual public PE names are undecorated. Name and ordinal lookup must agree.
- The loader reported `C:\windows\system32\dmusic32.dll` and
  `C:\windows\syswow64\dmusic32.dll` for the respective builtins, and the
  exact per-session `Z:\...\candidate\dmusic32.dll` snapshots for native.
  Builtin files matched the installed Wine images byte-for-byte; candidate
  snapshots lacked the Wine builtin marker. All eight kill/wait commands across
  the four sessions exited successfully. The artifacts contain the full proofs.
