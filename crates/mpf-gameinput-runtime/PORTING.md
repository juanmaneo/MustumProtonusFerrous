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

The native stubs accept raw pointer values, do not dereference arguments or
write outputs, and do not modify last error themselves. `PRIVATE` affects import
library generation, not named PE lookup: both private entries remain named
exports. `gameinput.def` and `gameinput-i686.def` map exactly those names and
ordinals. On x86 the internal stdcall symbols have `@4`, `@0`, and `@12` stack
sizes; on x64 the Windows x64 ABI applies. Wine's `DllCanUnloadNow` is supplied
by winecrt0 rather than `gameinput.c`.

The nonexported `mpf_gameinput_entry` mirrors winecrt0's default `DllMain`:
on process attach it calls `DisableThreadLibraryCalls(module)`, ignores its
result, and returns `TRUE`; all other reasons also return `TRUE` without that
call. The native DLL is built from a dependency-free `no_std` static library
without allocator, TLS, or CRT startup. The explicit PE entry and the only
inspected PE import, `KERNEL32.dll!DisableThreadLibraryCalls`, require the
operating system loader and kernel32.

Wine emits `FIXME` messages on the `ginput` channel in `GameInputCreate` and
`DllGetClassObject`; this port deliberately emits none. In particular Wine's
enabled `FIXME` evaluates `debugstr_guid` for both class arguments: null is
formatted as `(null)`, low nonzero values as `<guid-0x%04hx>`, and other values
are read and formatted as GUIDs. Inaccessible non-low GUID pointers can fault
when logging is enabled; this port never reads them. Wine logging may also have
observable diagnostic and side effects, so raw-pointer and last-error parity
is not claimed for enabled Wine logging. Even with `WINEDEBUG=-all`, lazy
channel initialization evaluates the formatting arguments on a first, cold
call to `DllGetClassObject`. On both architectures, an inaccessible GUID at
`0x12345000` produced a Wine access violation reading `0x1234500f`; this port
instead returned `CLASS_E_CLASSNOTAVAILABLE`. The live test rejects that mismatch.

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

From the repository root on Linux, install the Rust toolchains, the x64 Windows
GNU target, matching MinGW GCC and import libraries, and `/usr/bin/timeout`.
The following are the direct toolchain paths used by the retained runs on this
host; adjust them to installed toolchains on another machine. The outer Cargo
home must already contain the locked workspace dependencies. The builder does
not fetch or install tools.

```sh
X64_TOOLCHAIN=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu
X86_TOOLCHAIN=/home/neo/.rustup/toolchains/nightly-x86_64-unknown-linux-gnu
mkdir -p target/gameinput-validation/home target/gameinput-validation/tmp
export HOME="$PWD/target/gameinput-validation/home"
export TMPDIR="$PWD/target/gameinput-validation/tmp" TMP="$PWD/target/gameinput-validation/tmp" TEMP="$PWD/target/gameinput-validation/tmp"
export CARGO_HOME="$PWD/target/version-runtime-live-runner/cargo-home" CARGO_TARGET_DIR="$PWD/target"
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1

PATH="$X64_TOOLCHAIN/bin:/usr/bin:/bin" RUSTC="$X64_TOOLCHAIN/bin/rustc" \
  "$X64_TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- gameinput-dll
# target/gameinput-runtime/gameinput.dll
PATH="$X86_TOOLCHAIN/bin:/usr/bin:/bin" RUSTC="$X86_TOOLCHAIN/bin/rustc" \
  "$X86_TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- gameinput-dll --target i686-pc-windows-gnu --build-std
# target/gameinput-runtime/i686/gameinput.dll
```

The i686 `--build-std` option requires installed Rust `library/core` and
`library/vendor` sources, rebuilds core offline with scoped
`RUSTC_BOOTSTRAP=1`, and is accepted only for i686. Omit it if the i686 target
libraries are installed. The standalone packages and artifacts live under
`target/gameinput-runtime/`. These standalone build commands are not a security
sandbox; the live harness below confines its build subprocess.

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
  CARGO_MANIFEST_DIR="$PWD/crates/mpf-gameinput-runtime" CARGO="$X64_TOOLCHAIN/bin/cargo" \
  "$X64_TOOLCHAIN/bin/rustc" --edition=2021 --test \
  crates/mpf-gameinput-runtime/tests/live_runtime_oracle.rs -o target/gameinput-oracle

# Host tests only; both opt-in tests remain ignored.
target/gameinput-oracle --nocapture

# Isolated live x64 and i686 tests; the latter rebuilds core offline.
env -u MPF_GAMEINPUT_RUNTIME_TARGET -u MPF_GAMEINPUT_RUNTIME_BUILD_STD \
  MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_CARGO="$X64_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_GAMEINPUT_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_GAMEINPUT_RUNTIME_BUILD_STD=1 MPF_CARGO="$X86_TOOLCHAIN/bin/cargo" \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture

# Compare the retained completed runs below, or use the paths printed by new runs.
MPF_GAMEINPUT_X64_RUN="$PWD/target/gameinput-runtime-live-oracle/x86_64-pc-windows-gnu-1432703" \
  MPF_GAMEINPUT_X86_RUN="$PWD/target/gameinput-runtime-live-oracle/i686-pc-windows-gnu-1433283" \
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

The recorded runs from 2026-12-16 are:

| Architecture | Artifacts under `target/gameinput-runtime-live-oracle/` |
| --- | --- |
| x64 | `x86_64-pc-windows-gnu-1432703/` |
| i686, rebuilt core | `i686-pc-windows-gnu-1433283/` |

In each run the build and baseline probes succeeded. Both builtin and candidate
matched their independently generated expectations: **42 baseline rows and 32
synthetic entry rows per DLL**. The baseline checks the three nonforwarded
exports by name and ordinal, absent lookups, the empty PE resource directory,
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

The four saved traces agree across 41 portable baseline rows and all 32 entry
rows; the architecture-specific stack-control row is checked separately. All
entry subprocesses and all four sessions' kill and wait commands have zero
statuses. Saved loader paths identify the builtin `system32`/`syswow64` images
and the exact native snapshots. The harness checks the builtin prefix image
against the installed Wine image, verifies the builtin marker versus the native
snapshot, and uses `gameinput=b` or `gameinput=n` without fallback. It checks
both native definition files and winebuild's architecture-specific definition,
including `PRIVATE`; the probe has no static gameinput import. PE dumps and full
commands, traces and cleanup logs are retained with each run.

The test README also records its host test result. The retained runs were
inspected for this update, not rerun. All live calls use `WINEDEBUG=-all`.
The baseline calls `GameInputCreate` before `DllGetClassObject`, warming the
`ginput` channel before testing invalid GUID pointers. Subsequent cold-call runs
`x86_64-pc-windows-gnu-1437629/` and `i686-pc-windows-gnu-1438281/` exposed
the access-violation mismatch described above; the expanded live test is expected
to fail until the logging path is ported. Active Wine logging remains untested.
These results do not establish exact parity for arbitrary GUID pointers, native
Windows behavior, other Wine versions or architectures, real input support,
untested loader states, or whole-PE identity.
