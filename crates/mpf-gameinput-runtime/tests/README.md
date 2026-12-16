# Wine 11.22 gameinput native differential test

The ignored Linux live test compares a freshly built native DLL against the
installed **Wine 11.22** builtin. Both are independently checked against
source-derived expectations before their traces are compared. Failures never
substitute a stale DLL or fall back to the builtin for the native run. The
builtin is still attempted if the native build fails.

## Prerequisites and pinned sources

Requires working unprivileged `bwrap` user namespaces, `/usr/bin/timeout`, Wine
and winebuild 11.22, x86 and x64 MinGW, an installed Rust/Cargo toolchain, the
`gameinput-dll` xtask, and the offline Cargo cache used by the existing runtime
builder at `target/version-runtime-live-runner/cargo-home`. For i686, use a
nightly toolchain with rust-src and `--build-std` if an installed i686 standard
library is unavailable. Overrides `MPF_WINE`, `MPF_WINESERVER`, `MPF_WINEBUILD`
and `MPF_CARGO` select executables; Cargo must be an absolute installed binary.

Download these **six files only**, not a Wine checkout. The test hashes each
against commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`, checks the exact
spec and winecrt0 default bodies, and checks both native definitions against
winebuild's architecture-specific generated definitions:

```sh
mkdir -p target/wine/dlls/gameinput target/wine/libs/winecrt0
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/gameinput/gameinput.c -o target/wine/dlls/gameinput/gameinput.c
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/gameinput/gameinput.spec -o target/wine/dlls/gameinput/gameinput.spec
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/gameinput/Makefile.in -o target/wine/dlls/gameinput/Makefile.in
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/libs/winecrt0/dll_main.c -o target/wine/libs/winecrt0/dll_main.c
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/libs/winecrt0/dll_canunload.c -o target/wine/libs/winecrt0/dll_canunload.c
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/libs/winecrt0/Makefile.in -o target/wine/libs/winecrt0/Makefile.in
```

## Running

From the repository root, use direct installed compiler paths (the paths below
are examples for this host). The host harness also works before the native
crate exists; the live test requires it and the builder. Keep all temporary
state under `target/`:

```sh
mkdir -p target/gameinput-host/home target/gameinput-host/tmp
env -i PATH=/usr/bin:/bin HOME="$PWD/target/gameinput-host/home" TMPDIR="$PWD/target/gameinput-host/tmp" \
  CARGO_MANIFEST_DIR="$PWD/crates/mpf-gameinput-runtime" \
  CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc --edition=2021 --test \
  crates/mpf-gameinput-runtime/tests/live_runtime_oracle.rs -o target/gameinput-oracle
target/gameinput-oracle --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 MPF_GAMEINPUT_RUNTIME_TARGET=i686-pc-windows-gnu MPF_GAMEINPUT_RUNTIME_BUILD_STD=1 \
  MPF_CARGO=/home/neo/.rustup/toolchains/nightly-x86_64-unknown-linux-gnu/bin/cargo \
  target/gameinput-oracle --ignored --exact native_gameinput_matches_wine_builtin --nocapture
```

Use the two printed artifact directories to compare architectures explicitly:

```sh
MPF_GAMEINPUT_X64_RUN=/absolute/path/to/x86_64-pc-windows-gnu-RUN \
MPF_GAMEINPUT_X86_RUN=/absolute/path/to/i686-pc-windows-gnu-RUN \
  target/gameinput-oracle --ignored --exact compare_architectures --nocapture
```

The comparison rechecks each of the four complete traces against its own
architecture's expectation and requires all portable rows to match. Only the
architecture-specific stack-control row is excluded from the cross-architecture
comparison; each version of that row is independently checked first.

Every child command is foreground, timeout-bounded, and run under mandatory
bubblewrap with a cleared environment, read-only host/repository except
`target/`, target-backed `/tmp` and `/dev/shm`, masked `/run`, and private
network. Both Wine sessions use fresh win64/new-WoW64 prefixes and attempt both
bounded `wineserver -k` and `-w` even on failure. Commands, statuses, source
hashes, definitions, PE dumps, traces, exact loader paths, and cleanup logs are
retained under `target/gameinput-runtime-live-oracle/`. Like the template, the
sandbox assumes trusted tools and no adversarial concurrent path replacement.

## What is tested

- The spec's stdcall exports are ordinal 1 `GameInputCreate` (`E_NOTIMPL`),
  ordinal 2 `DllCanUnloadNow` (`S_FALSE`), and ordinal 3 `DllGetClassObject`
  (`CLASS_E_CLASSNOTAVAILABLE`). PRIVATE is import-definition policy, **not**
  absence from the PE: all three names and ordinals must resolve to the same
  non-forwarded addresses. Both native `.def` files and winebuild's generated
  `.def` are checked including PRIVATE and x86 decoration.
- Each DLL has 42 baseline rows: exact export shape and absent names/ordinals,
  no PE resource directory, 36 calls, x86 stack-control or x64 applicability,
  and real repeated load, thread attach/detach, final free, reload and free.
  The pointer-taking calls exercise null, invalid, aliased, writable guarded,
  inaccessible and read-only inputs/outputs. Writable buffers must stay intact;
  two alternating last-error sentinels must survive. On x86 each call measures
  stdcall stack balance; cdecl controls prove detection of 4- and 12-byte errors.
- In 32 separate disposable processes per DLL, the real PE entrypoint is called
  with eight reasons, two reserved values and both return values for a reversible
  `kernel32!DisableThreadLibraryCalls` IAT hook. The test checks the real
  resolved slot, executable entry section, direct hook control, call count and
  module, TRUE result, x86 stack balance, and restored IAT value and protection.
  Synthetic calls do **not** intercept the loader's original attach; they exit
  without a second detach. The separate baseline does the normal lifecycle.
- The builtin image must be byte-identical to the installed architecture's Wine
  image and carry the Wine builtin marker. The native snapshot must lack that
  marker, be loaded from its exact absolute path using `gameinput=n` (no
  fallback), and the probe has no static gameinput import.

All calls use `WINEDEBUG=-all`. Separate cold-channel probes showed a real
mismatch: with an inaccessible GUID at `0x12345000`, Wine raises a read access
violation at `0x1234500f`, while the candidate returns normally. The expanded
live test requires Wine's result on both sides and fails until this is ported.
Active Wine logging remains untested. These tests do not prove behavior on other
architectures, Windows, real game input devices, or untested loader states.

## Recorded run (2026-12-16)

- Host: 3 passed, 2 opt-in tests ignored, including an actual mount/environment/
  network isolation check.
- x64: passed at `target/gameinput-runtime-live-oracle/x86_64-pc-windows-gnu-1432703/`.
- x86: passed at `target/gameinput-runtime-live-oracle/i686-pc-windows-gnu-1433283/`.
- Each builtin and native DLL independently matched 42 baseline plus 32 entry
  rows; four cross-architecture traces then matched over 41 portable baseline
  and 32 entry rows. All four sessions' kill and wait commands exited 0.
- Later cold-channel runs `x86_64-pc-windows-gnu-1437629/` and
  `i686-pc-windows-gnu-1438281/` found the mismatch above on both architectures.
  The old cross-architecture pass predates these additional checks.
