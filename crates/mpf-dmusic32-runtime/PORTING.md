# Native `dmusic32.dll` porting notes

## Scope and reference

**Status: partial; Wine diagnostic output is not implemented.**

This is a native Windows PE implementation of the **Wine 11.22** `dmusic32`
stubs for x86 and x64 only, not an implementation of DirectMusic or a port of
native Windows `dmusic32.dll`. The reference is Wine tag `wine-11.22`, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:

- `dlls/dmusic32/dmusic32.spec`, `dmusic32_main.c` and `Makefile.in`;
- `libs/winecrt0/dll_main.c` for Wine's default DLL entry point.

The source files inspected under `target/wine/` match the SHA-256 values embedded
in `tests/live_runtime_oracle.rs`. Hash checks establish content equality to the
pinned expectations, not independent Git provenance. The separate portable model
in `crates/mpf-dmusic32` is not linked into this runtime.

## Contract and implementation

| Ordinal | Public PE name | Wine signature | Result |
| --- | --- | --- | --- |
| 1 | `CreateCDirectMusicEmulatePort` | `HRESULT WINAPI (LPVOID, LPVOID, LPVOID)` | `S_OK` (0) |
| 2 | `EnumLegacyDevices` | `HRESULT WINAPI (LPVOID, LPVOID)` | `S_OK` (0) |

Both source functions are undocumented stubs: they ignore all arguments, perform
no argument reads or writes, and return a 32-bit `HRESULT`. The Rust exports in
`src/lib.rs` do the same. The `.def` files expose only those two undecorated names
and ordinals. On x86 `WINAPI`/`extern "system"` is stdcall: the callee pops 12
and 8 bytes respectively, and `dmusic32-i686.def` maps to the corresponding
internal `@12` and `@8` symbols. On x64 the Windows x64 ABI applies; there is no
stdcall stack-pop distinction.

Wine's default `DllMain` calls `DisableThreadLibraryCalls(instance)` on process
attach, ignores its result, and always returns `TRUE`. The nonexported
`mpf_dmusic32_entry` implements that behavior; the builder selects it as the PE
entry point. Host unit tests mock the native call and check the module, reasons,
and both success and failure returns. The live oracle also hooks the import while
making synthetic calls to the loaded PE entry, as described below. Those calls do
not intercept the loader's original process attach or prove that its thread
notifications were disabled.

Wine emits a `dmusic32` `FIXME` from each stub; the native runtime deliberately
omits Wine debug-channel logging. The dependency-free Rust static library is
`no_std` on Windows, with no allocator, TLS, or CRT startup.
`xtask/src/dmusic32_dll.rs` links it with MinGW using `-nostdlib`, the appropriate
definition and an explicit entry point. Although the link command supplies
`-lkernel32 -lucrtbase`, the inspected x86 and x64 candidate PE dumps import only
`KERNEL32.dll`, specifically `DisableThreadLibraryCalls`. That is a native OS
dependency, not a kernel32 port.

The builder also compiles `dmusic32.rc` with the architecture-matched MinGW
`windres` and links its resource object. It validates the single neutral
`RT_VERSION`/ID 1 resource layout and changes only the type fields of the three
valueless `StringFileInfo`, `040904B0` and `VarFileInfo` containers from windres's
1 to Wine wrc's 0. The resource supplies file/product version `5.3.0.900`, the
`Wine DirectMusic Legacy Port` description, and the other strings and translation
shown in `dmusic32.rc`. The saved x86 and x64 candidates match their installed
Wine 11.22 version-resource leaf byte-for-byte; see the evidence below.

## Build

Run from the repository root on Linux. Prerequisites are an installed Rust/Cargo
toolchain, x64 Windows GNU Rust target libraries, `/usr/bin/timeout`, and the
matching MinGW GCC, windres, preprocessor and import libraries. For x86, either
install the i686 Windows GNU target libraries or use `--build-std` with installed
Rust `library/core` and `library/vendor` sources. The latter rebuilds core offline using scoped
`RUSTC_BOOTSTRAP=1`; it is accepted only for i686. The builder does not install or
download tools, and its standalone package under `target/` points to the actual
runtime source. The outer Cargo invocation also needs a cache containing the
workspace's locked dependencies. Seed the indicated Cargo home beforehand (for
example with `cargo fetch --locked` using that `CARGO_HOME`, with network access)
if it is not already populated.

```sh
# Resolve the installed toolchain before changing HOME; use its real binaries.
TOOLCHAIN="$(rustc --print sysroot)"
mkdir -p target/dmusic32-porting/home target/dmusic32-porting/tmp target/version-runtime-live-runner/cargo-home
export PATH="$TOOLCHAIN/bin:/usr/bin:/bin"
export RUSTC="$TOOLCHAIN/bin/rustc"
export CARGO_HOME="$PWD/target/version-runtime-live-runner/cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
export HOME="$PWD/target/dmusic32-porting/home"
export TMPDIR="$PWD/target/dmusic32-porting/tmp" TMP="$PWD/target/dmusic32-porting/tmp" TEMP="$PWD/target/dmusic32-porting/tmp"
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1

# x64 (default)
"$TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- dmusic32-dll
# target/dmusic32-runtime/dmusic32.dll

# x86, with an offline core rebuild; omit --build-std if target core is installed.
"$TOOLCHAIN/bin/cargo" run --locked --offline -p xtask -- dmusic32-dll --target i686-pc-windows-gnu --build-std
# target/dmusic32-runtime/i686/dmusic32.dll
```

These standalone build commands are not themselves bubblewrap-confined. They
use target-local build artifacts, a lane-local Cargo home and temporaries for
the Rust archive, but the invoking environment and outer Cargo process are not
a security sandbox. The linker disables x86 stdcall fixups and suppresses the PE
timestamp; this is not a claim that complete DLL files are byte-identical to Wine.

## Live oracle and isolation

`tests/live_runtime_oracle.rs` is Linux-only and its live test is ignored unless
explicitly requested. In addition to the build prerequisites, it requires Wine
and winebuild reporting exactly 11.22, wineserver, both matching MinGW
GCC/objdump tools and headers, `/usr/bin/bwrap`, and usable unprivileged user and
network namespaces. Both lanes create fresh win64 prefixes; x86 needs working
new-WoW64 support. The harness expects the installed builtin images at
`/usr/lib/wine/{x86_64,i386}-windows/dmusic32.dll`.

Before running, put the four pinned Wine files under `target/wine/`. The exact
`curl` commands and required paths are in `crates/mpf-dmusic32-runtime/tests/README.md`;
this is an explicit network preparation step, not something the oracle downloads.
It verifies their hashes, exact spec, default entry source, and architecture-specific
`winebuild --def` output. With the build environment above and the seeded offline
Cargo home, compile the dependency-free host harness and run it in the foreground:

```sh
CARGO_MANIFEST_DIR="$PWD/crates/mpf-dmusic32-runtime" CARGO="$TOOLCHAIN/bin/cargo" \
  "$TOOLCHAIN/bin/rustc" --edition=2021 --test \
  crates/mpf-dmusic32-runtime/tests/live_runtime_oracle.rs \
  -o target/dmusic32-porting/oracle

# Host checks only; the live test remains ignored.
target/dmusic32-porting/oracle --nocapture

# Opt-in x64, then x86 with offline core rebuild.
MPF_DMUSIC32_RUNTIME_LIVE=1 MPF_CARGO="$TOOLCHAIN/bin/cargo" \
  target/dmusic32-porting/oracle --ignored --nocapture
MPF_DMUSIC32_RUNTIME_LIVE=1 MPF_DMUSIC32_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_DMUSIC32_RUNTIME_BUILD_STD=1 MPF_CARGO="$TOOLCHAIN/bin/cargo" \
  target/dmusic32-porting/oracle --ignored --nocapture
```

`MPF_DMUSIC32_RUNTIME_TARGET` defaults to x64; the only accepted values are
`x86_64-pc-windows-gnu` and `i686-pc-windows-gnu`. Leave
`MPF_DMUSIC32_RUNTIME_BUILD_STD` unset unless selecting the i686 core rebuild.
`MPF_WINE`, `MPF_WINESERVER`, and `MPF_WINEBUILD` override their respective
`/usr/bin/` executables; `MPF_CARGO` must be an absolute installed Cargo path.
The live harness always uses the offline cache at
`target/version-runtime-live-runner/cargo-home` and builds a fresh candidate; it
still attempts the builtin if the candidate build fails, but never uses a stale
DLL in its place.

Each live subprocess, including build, Wine and cleanup, uses mandatory bwrap
and a cleared environment: the host and repository are read-only **except the
entire repository `target/`**, which is writable. `/tmp` and `/dev/shm` are
session-specific target-backed writable mounts, `/run` is masked, `/dev` is
read-only except for the `/dev/null` device and target-backed `/dev/shm`, user
and network namespaces are unshared, and capabilities are dropped. Subprocesses
are timeout-bounded; each initialized session attempts both `wineserver -k` and
`-w`, including on failure. The outer test process and the preparation commands
are not confined. This arrangement assumes trusted tools and no adversarial
concurrent path replacement; it is not a guarantee against a malicious tool.

## Evidence and limits

The expanded oracle has separate traces per DLL per architecture:

- **25 baseline rows:** repeat load, exact nonforwarded PE exports and nine
  absent lookups, stack control, 20 export calls, and two thread/lifecycle rows.
  The ten cases per export cover null, invalid, guarded, aliased, inaccessible and
  read-only pointers, with unchanged writable buffers, `S_OK`, and alternating
  unchanged last-error sentinels. On x86 each call checks stack balance; a cdecl
  negative control measures a 12-byte mismatch. The x64 stack control is not
  applicable. Loader checks include repeat load/free, a thread, and final
  unload/reload.
- **32 synthetic entry rows:** eight reasons (`0`, `1`, `2`, `3`, `4`,
  `0x7fffffff`, `0x80000000`, `0xffffffff`) crossed with two hook returns and
  two reserved-pointer values. Each case runs in a separate process, checks that
  the PE entry is in an executable section, and temporarily replaces the unique
  resolved `kernel32!DisableThreadLibraryCalls` IAT slot with a recording hook.
  The independent expectation requires `TRUE` for every call, one hook call
  with the loaded module only for process attach, a direct hook positive control,
  and restoration of the original IAT value and page protection. The x86 probe
  also measures entry stack balance. Wine's builtin PE entry is a CRT wrapper;
  after its synthetic call the process terminates without a second detach or
  unload, while the baseline probe exercises the normal lifecycle separately.
  **These are synthetic entry calls, not interception of the original loader
  attach.**
- **Version resources:** the probe dynamically enumerates `RT_VERSION` names
  and languages, reads each complete leaf, and parses the full version tree. It
  compares names/languages, all parsed semantics and exact bytes including
  padding; an absent builtin cannot pass. Each saved DLL produced one resource
  row and one count row. A separately built resource-less control must report
  `versions count=0` in each session. The test does not hardcode optional fields
  or use an empty result as parity.

Inspected saved Wine 11.22 runs (2026-12-16):

| Architecture | Artifacts under `target/dmusic32-runtime-live-oracle/` |
| --- | --- |
| x64 | `x86_64-pc-windows-gnu-1408601/` |
| x86, rebuilt core | `i686-pc-windows-gnu-1409198/` |

In each run, build and baseline probe statuses are zero; both baseline traces
match the 25-row `expected.trace`, and both 32-row `entry.trace` files match
`entry-expected.trace`. All 32 individual entry statuses per side are zero.
`version-comparison.txt` reports equal names/languages, semantics and bytes, and
the four session controls report zero version resources. Each observed leaf is
ID `1`, language `0000`, and 908 bytes. A separate read-only PE resource-tree
audit of the saved candidates and installed Wine images found no resource types
other than `RT_VERSION`, with exactly that one leaf in each; its SHA-256 is
`4529b7a78af36792f294dc5ce38cd1064fc8669b5d7148830b1c9bfad826f256` for all
four images. The live version enumeration itself checks `RT_VERSION`, not all
resource types. These results do not claim whole-PE byte equality.

The `probe.stderr` files identify the builtin `system32`/`syswow64` paths and the
absolute native candidate snapshots; all eight saved kill/wait statuses are zero.
The harness checks the builtin prefix image against the installed Wine image and
its builtin marker, checks the native snapshot lacks that marker, uses
`WINEDLLOVERRIDES=dmusic32=b` or `dmusic32=n` without fallback, and rejects a
static dmusic32 import in the probe. Full command, PE, entry, resource, source,
trace and cleanup logs are in those artifact directories.

The saved live sessions were inspected for this update, not rerun;
`tests/README.md` records 10 host tests passed and one live test ignored. The
live harness sets `WINEDEBUG=-all`, so these runs do not compare debug emission.
They do not establish native Windows behavior, other Wine versions or
architectures, a workspace coverage gate, or full compatibility beyond the
stated Wine-stub contract. If tests expand, update these counts and evidence.
