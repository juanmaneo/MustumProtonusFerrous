# Native `gameinput.dll` porting notes

## Reference and scope

This is a **partial** x86 and x64 Windows ABI port of the Wine 11.22 stubs, not
Microsoft GameInput or input-device functionality. The reference is Wine commit
[`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`](https://github.com/wine-mirror/wine/tree/9f8c4ae4d35c7ff4153267aba9618c026f5f5583):
`dlls/gameinput/gameinput.c`, `gameinput.spec`, `Makefile.in`, and the default
`libs/winecrt0/dll_canunload.c` and `dll_main.c`. The fetched pinned files have
these SHA-256 values (fetching by commit URL is not an independent Git provenance
verification):

| File | SHA-256 |
| --- | --- |
| `gameinput.c` | `288b5d48bebf7b350261ede3a9ea95857467cae41d49a6e8e4673098a67c079c` |
| `gameinput.spec` | `9117f42884432d9aad4b86284270ef3bf420a1eb51011ee1f5c738413d6fe3da` |
| `Makefile.in` | `d47e1e8830845556453441fea7338dce79791bf0f0b4356f0937e1ebfaac225e` |
| `dll_canunload.c` | `14fe40c35da82cc051d9759c3575ebaf64244ebb54a92904302ad77f116856e4` |
| `dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |

## ABI and behavior

| Ordinal | Name | Wine spec | HRESULT |
| --- | --- | --- | --- |
| 1 | `GameInputCreate` | `stdcall (ptr)` | `E_NOTIMPL` (`0x80004001`) |
| 2 | `DllCanUnloadNow` | `stdcall -private ()` | `S_FALSE` (`1`) |
| 3 | `DllGetClassObject` | `stdcall -private (ptr ptr ptr)` | `CLASS_E_CLASSNOTAVAILABLE` (`0x80040111`) |

On normal return, the native stubs return the HRESULTs above without writing
output storage. Output pointers are only formatted as raw values; class and
interface GUID pointers can be read by the logging path described below.
`PRIVATE` affects import library generation, not named PE lookup: both private
entries remain named exports. `gameinput.def` and `gameinput-i686.def` map
exactly those names and ordinals. On x86 the internal stdcall symbols have
`@4`, `@0`, and `@12` stack sizes; on x64 the Windows x64 ABI applies. Wine's
`DllCanUnloadNow` is supplied by winecrt0 rather than `gameinput.c`.

The nonexported `mpf_gameinput_entry` mirrors winecrt0's default `DllMain`:
on process attach it calls `DisableThreadLibraryCalls(module)`, ignores its
result, and returns `TRUE`; all other reasons also return `TRUE` without that
call. The native DLL is built from a dependency-free `no_std` Rust static
library without a Rust allocator, TLS, or CRT startup. This does **not** mean
CRT-free: the builder links `-lkernel32 -lucrtbase`. Both final native PE
import tables contain only `KERNEL32.dll!DisableThreadLibraryCalls`,
`GetLastError`, `SetLastError`, `GetModuleHandleW`, and `GetProcAddress`.
The Rust formatters initialize and write the assembly caller's private buffers
using volatile byte stores; the final x86/x64 disassemblies contain no calls
inside any formatter and no CRT imports. The Wine debug helpers are resolved
dynamically, not imported statically from ntdll.

### Wine-helper-backed `ginput` logging

`src/debug_x86.S` and `src/debug_x86_64.S` implement the `FIXME` paths for
`GameInputCreate` and `DllGetClassObject` using ntdll's `__wine_dbg_header`,
`__wine_dbg_output`, and `__wine_dbg_strdup` when available. Assembly owns the
channel, raw flag checks, lazy resolver, atomically published helper caches,
and all helper calls. Lookup saves and restores last error. `src/debug.rs`
contains only bounded formatting leaves using the assembly caller's private
buffers. Wine supplies channel initialization, headers, output and
temporary-string storage. Null GUIDs return static `(null)` without invoking
the formatter, resolver or `strdup`; low nonzero values format as
`<guid-0x%04hx>` and are duplicated. Other values are read and formatted as
GUIDs. The tested serial calls preserve the last-error sentinel and output
guards; this is not an unconditional guarantee about arbitrary backend effects.

`DllGetClassObject` preserves argument-evaluation order: read RIID, format and
duplicate RIID, then read, format and duplicate CLSID, then header and output.
The GUID load sequence matches the inspected architecture-specific Wine code:
x64 reads byte +15, dword +0, bytes +14 through +8, then words +6 and +4;
x86 reads bytes +15 through +8, words +6 and +4, then dword +0.
Potentially faulting caller-GUID reads, resolver calls, and debug-helper calls
occur in standalone assembly, with no active Rust formatter frames. The x64
wrappers supply handler-free SEH unwind metadata; x86 preserves stdcall cleanup.
Assembly owns the mutable `ginput` channel record, initially flagged `0xff`,
without constructing Rust references to storage that Wine mutates. These fixes
do not establish correctness of every logging exception or concurrent call.

On a first, cold `DllGetClassObject` call, GUID formatting arguments are still
evaluated before lazy channel initialization, even with `WINEDEBUG=-all`.
An inaccessible GUID at `0x12345000` can thus fault reading `0x1234500f`.
Once the channel is warm and disabled, GUID reads are skipped; when FIXME is
enabled they continue. The former native-return-versus-Wine-fault mismatch is
**resolved in the retained cold-call and serial logging cases**, including
caller SEH unwind and continuation on both architectures. This is not evidence
for arbitrary pointer access patterns or exceptions inside the backend.

### Open logging work: status remains partial

- The winecrt0 **native-Windows fallback is missing**. When the Wine header
  helper is unavailable, the current path permanently disables this channel
  instead of providing winecrt0's fallback diagnostics. Native Windows has
  **not been tested**.
- The RIID/CLSID duplication order and backend exception boundaries are now
  implemented in assembly and reviewed in both final disassemblies. The tracked
  tests cover caller-GUID read faults, not injected resolver/header/output/
  `strdup` exceptions, scratch-ring aliasing or prefilled output-buffer overflow.
  No dedicated runtime regression for those side effects is claimed.
- Serial cold/warm cases do not prove concurrent channel initialization,
  helper-cache publication, temporary-string side effects, reentrancy, or
  behavior under concurrent GUID mutation. Atomic helper caches and
  assembly-owned channel storage are not a concurrency-parity test.

## Resources and Wine loader preference

The pinned Makefile specifies no resource source, and the native builder links
no resource object. In the retained live runs, both the Wine builtin and native
images on each architecture have zero PE resource-directory RVA and size: no
referenced resources, including version resources. The probe checks the loaded
PE directory; it does not enumerate resources across Wine installations.

The Makefile does specify `-Wb,--prefer-native`. Wine's pinned
`tools/winebuild/build.h` defines `IMAGE_DLLCHARACTERISTICS_PREFER_NATIVE` as
Wine-specific bit `0x0010`. `tools/winebuild/main.c` sets it, and
`spec32.c`'s `--builtin` path writes both the `Wine builtin DLL` DOS-stub
signature and, if requested, that bit. In the pinned
`dlls/ntdll/unix/virtual.c`, builtin PE mapping rejects non-builtins and, when
native preference is requested, skips a builtin carrying this bit; the `.so`
path has an analogous check in `dlls/ntdll/unix/loader.c`. Actual selection also
depends on loader search and overrides.

This is a **native** DLL: the builder neither adds a Wine builtin signature nor
sets Wine's preference bit. Blindly calling `winebuild --builtin` would change
its identity, not merely reproduce a native DLL's semantics; putting the bit on
an ordinary native PE would not reproduce builtin selection policy. The native
image therefore does not claim identical default Wine load-order behavior.
Use an appropriate explicit loader override when testing which image is loaded.
The installed Wine images have `DllCharacteristics` `0x0170` (x64) and
`0x0150` (x86); these native builds have `0x0160` and `0x0140` respectively.
Whole PE headers and files are not claimed identical.

## Build

From the repository root on Linux, use an installed Rust toolchain, the x64
Windows GNU target, matching MinGW GCC and kernel32/UCRT import libraries, and
`/usr/bin/timeout`. The installed stable toolchain on this host is
`rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)`.
It has the x64 target and Rust `library/core` and `library/vendor` sources, but
no installed i686 target libraries. These examples use its direct paths for
both architectures; adjust them on another machine. The outer Cargo home must
already contain the locked workspace dependencies. The builder does not fetch
or install tools.

```sh
STABLE_TOOLCHAIN=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu
mkdir -p target/gameinput-validation/home target/gameinput-validation/tmp
export HOME="$PWD/target/gameinput-validation/home"
export TMPDIR="$PWD/target/gameinput-validation/tmp" TMP="$PWD/target/gameinput-validation/tmp" TEMP="$PWD/target/gameinput-validation/tmp"
export CARGO_HOME="$PWD/target/version-runtime-live-runner/cargo-home" CARGO_TARGET_DIR="$PWD/target"
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1

PATH="$STABLE_TOOLCHAIN/bin:/usr/bin:/bin" RUSTC="$STABLE_TOOLCHAIN/bin/rustc" \
  "$STABLE_TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- gameinput-dll
# target/gameinput-runtime/gameinput.dll
PATH="$STABLE_TOOLCHAIN/bin:/usr/bin:/bin" RUSTC="$STABLE_TOOLCHAIN/bin/rustc" \
  "$STABLE_TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- gameinput-dll --target i686-pc-windows-gnu --build-std
# target/gameinput-runtime/i686/gameinput.dll
```

The i686 `--build-std` option requires installed Rust `library/core` and
`library/vendor` sources, rebuilds core offline with scoped
`RUSTC_BOOTSTRAP=1` inside the builder, and is accepted only for i686. A nightly
outer toolchain is not required by this implementation. Omit `--build-std` if
the selected toolchain has i686 target libraries installed. The retained runs
below used stable for x64 and nightly for the i686 DLL build; these stable-only
examples were not rerun for this documentation update. The standalone packages
and artifacts live under `target/gameinput-runtime/`. These standalone build
commands are not a security sandbox; the live harness below confines its build
subprocess.

## Isolated live tests

See `tests/README.md` for the six pinned source downloads and full prerequisites.
They include Wine and winebuild 11.22, wineserver, MinGW GCC and objdump for
the selected architecture, working bubblewrap user and network namespaces, and
the seeded offline Cargo cache above. The harness expects Wine's installed
builtins at `/usr/lib/wine/x86_64-windows/gameinput.dll` and
`/usr/lib/wine/i386-windows/gameinput.dll`. Both lanes use fresh win64 prefixes;
x86 needs working new-WoW64 support. Source preparation and host test setup are
not sandboxed.

After preparing the six fixtures and setting the toolchain variables above, run
from the repository root:

```sh
mkdir -p target/gameinput-host/home target/gameinput-host/tmp
env -i PATH=/usr/bin:/bin HOME="$PWD/target/gameinput-host/home" TMPDIR="$PWD/target/gameinput-host/tmp" \
  CARGO_MANIFEST_DIR="$PWD/crates/mpf-gameinput-runtime" CARGO="$STABLE_TOOLCHAIN/bin/cargo" \
  "$STABLE_TOOLCHAIN/bin/rustc" --edition=2021 --test \
  crates/mpf-gameinput-runtime/tests/live_runtime_oracle.rs -o target/gameinput-oracle

# Host tests only; four opt-in tests remain ignored.
target/gameinput-oracle --nocapture

# Isolated main and strict-logging tests for x64.
env -u MPF_GAMEINPUT_RUNTIME_TARGET -u MPF_GAMEINPUT_RUNTIME_BUILD_STD \
  MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_CARGO="$STABLE_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture
env -u MPF_GAMEINPUT_RUNTIME_TARGET -u MPF_GAMEINPUT_RUNTIME_BUILD_STD \
  MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_CARGO="$STABLE_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_ginput_logging_matches_wine --nocapture

# Repeat both suites for i686, rebuilding core offline.
MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_GAMEINPUT_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_GAMEINPUT_RUNTIME_BUILD_STD=1 MPF_CARGO="$STABLE_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_GAMEINPUT_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_GAMEINPUT_RUNTIME_BUILD_STD=1 MPF_CARGO="$STABLE_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_ginput_logging_matches_wine --nocapture

# Compare retained completed main runs, or use the paths printed by new runs.
MPF_GAMEINPUT_X64_RUN="$PWD/target/gameinput-runtime-live-oracle/x86_64-pc-windows-gnu-1722878" \
  MPF_GAMEINPUT_X86_RUN="$PWD/target/gameinput-runtime-live-oracle/i686-pc-windows-gnu-1723587" \
  target/gameinput-oracle --ignored --exact compare_architectures --nocapture
```

`MPF_GAMEINPUT_RUNTIME_TARGET` defaults to x64 and accepts only
`x86_64-pc-windows-gnu` and `i686-pc-windows-gnu`;
`MPF_GAMEINPUT_RUNTIME_BUILD_STD` must be unset or `1` and is i686-only. Omit it
when using installed i686 target libraries. `MPF_WINE`, `MPF_WINESERVER`, and
`MPF_WINEBUILD` override the `/usr/bin/` executable paths; `MPF_CARGO` must be
an absolute installed Cargo path. The harness builds a fresh candidate and still
attempts the builtin if the build fails, without substituting a stale DLL.

Live subprocesses, including the build, Wine and cleanup, are timeout-bounded
and use mandatory bubblewrap with a cleared environment. The host and repository
are read-only except the entire repository `target/`, which is writable;
`/tmp` and `/dev/shm` are target-backed, `/run` is masked, and `/dev` is
read-only except `/dev/null` and target-backed `/dev/shm`. User and network
namespaces are unshared and capabilities dropped. Each initialized session
attempts both `wineserver -k` and `-w`, even on failure. The outer harness and
preparation are not confined; this assumes trusted tools and no adversarial
concurrent path replacement. Do not run Wine directly outside the sandbox.

## Retained evidence and limits

The final tracked Cargo verification from 2026-12-16 is recorded in
`target/gameinput-final-20261216/evidence.json`, with invocations, statuses and
Cargo logs beside it. It was rerun after the assembly boundary, evaluation-order,
null/low GUID and formatter CRT-call fixes. See `tests/README.md` for the
independent expected logging matrix and test methodology.

| Suite | Architecture | Artifacts under `target/gameinput-runtime-live-oracle/` |
| --- | --- | --- |
| Main | x64 | `x86_64-pc-windows-gnu-1722878/` |
| Main | i686, rebuilt core | `i686-pc-windows-gnu-1723587/` |
| Strict logging | x64 | `logging-x86_64-pc-windows-gnu-1720944/` |
| Strict logging | i686, rebuilt core | `logging-i686-pc-windows-gnu-1721796/` |

### Main ABI, entry and cold-channel results

Both main tests passed. Builtin and candidate each matched independently
generated expectations: **42 baseline + 32 synthetic entry + 4 cold rows per
DLL**, or **312 rows** across both DLLs and architectures. The baseline checks
the three nonforwarded exports by name and ordinal, absent lookups, the empty
PE resource directory,
36 calls with return values, unchanged guarded buffers and last-error
sentinels, plus repeat-load, thread and unload/reload behavior. Pointer-taking
calls include null, invalid, aliased, inaccessible and read-only values. On x86
all calls check stack balance; cdecl negative controls detect 4- and 12-byte
mismatches.

The entry probe uses a separate disposable process per case, crossing eight
reasons with two hook results and two reserved values. It locates the executable
PE entry and hooks the resolved `kernel32!DisableThreadLibraryCalls` IAT slot;
it checks the result, call and module, positive control, x86 stack balance, and
restoration of the slot and page protection. Wine's PE entry includes CRT
processing. These are synthetic calls, **not** interception of the original
loader attach; the separate baseline exercises normal loader lifecycle.

The four cold-channel cases use `WINEDEBUG=-all` and require the same return
or precise access violation on both sides, including the GUID read at
`0x1234500f`. The tracked `compare_architectures` test also passed: the four
saved traces agree across **41 portable baseline + 32 entry + 4 cold rows**
(77 portable rows per trace); the architecture-specific stack-control row is
checked separately. Saved loader paths identify the builtin
`system32`/`syswow64` images and the exact native snapshots. The harness checks
the builtin prefix image
against the installed Wine image, verifies the builtin marker versus the native
snapshot, and uses `gameinput=b` or `gameinput=n` without fallback. It checks
both native definition files and winebuild's architecture-specific definition,
including `PRIVATE`; the probe has no static gameinput import. PE dumps and full
commands, traces and cleanup logs are retained with each run.

### Serial strict-logging results

Both `native_ginput_logging_matches_wine` tests passed. Each uses a fresh
process for every combination of sixteen scenarios and three settings:
`-all`, `-all,fixme+ginput`, and `-all,+ginput,fixme-ginput`. Across builtin and
native x86/x64 lanes the audit counts **192 cases, 816 steps: 180 caught/unwound
exceptions and 636 returns**. The matrix includes cold/warm, valid, bad-CLSID,
bad-RIID, both-bad, caller-control and eight null/low GUID combinations.
Exceptions require access-violation
code, flags, operation and address, last error, unchanged output guards, stack
restoration, and actual caller SEH continuation, not just a printed fault.

The FIXME-enabled setting produced **196 exact debug messages** (49 per DLL per
architecture); all **128 non-FIXME processes** emitted no debug messages. Entire
stdout/stderr streams are checked against independent expectations and compared
between builtin and candidate (48 pairs per architecture), including order,
GUID and pointer formatting, CRLF/LF and final newlines. Only validated thread
IDs and independently verified per-lane DLL paths are normalized; no lines are
filtered. This supersedes the old claim that active logging was untested or
that the expanded cold-call oracle was expected to fail.

### Audit and coverage limits

The final host run passed **7 tests with 4 opt-in tests ignored**, including
isolation and strict logging/negative checks. All eight live sessions' **16
kill/wait commands exited 0**. Source/builder hashes were unchanged during those
runs; main and logging used identical native DLL snapshots per architecture.
Disassembly and import evidence for the formatter-only change is retained under
`target/gameinput-formatter-no-foreign-calls-20261216/`.

No builtin/native mismatches remain **within these tested serial cases**. The
baseline warms the channel with `GameInputCreate` before invalid GUID cases;
the separate cold and logging suites cover the listed cold/warm transitions.
The baseline also exercises thread lifecycle, but it is not a concurrent
logging stress test. None of these results proves the untested scratch-ring
side effects or backend exceptions listed above, or establishes parity for
arbitrary GUID access patterns, concurrent initialization/calls, native Windows,
other Wine versions or architectures, real input devices, untested loader states,
or whole-PE identity. The missing native-Windows fallback is an implementation
gap, not merely a test limitation. The port remains **partial**.
