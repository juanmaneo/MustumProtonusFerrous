# `version.dll` Phase 5 runtime port

Reference: Wine 11.22 `target/wine/dlls/version/version.c` and `version.spec`.
This crate supplies loadable Windows x86 and x64 ABI runtimes, distinct from
`crates/mpf-version`, which remains a separate safe Rust behavior model. The
runtime does not link that model or other MPF crates. **The port remains partial**:
using native `kernelbase`/`kernel32` imports does not complete their Rust ports or
establish full `version.dll` parity.

## Build

From the repository root, with dependencies already cached:

```sh
CARGO_NET_OFFLINE=true cargo xtask version-dll
```

The locked, offline outer-Cargo equivalent is:

```sh
cargo run --locked --offline -p xtask -- version-dll
```

Prerequisites must already be installed: the Rust `x86_64-pc-windows-gnu` target,
`x86_64-w64-mingw32-dlltool`, `x86_64-w64-mingw32-gcc`, the MinGW kernel32 and UCRT
import libraries (`-lkernel32 -lucrtbase`), and `/usr/bin/timeout`. The task neither
installs tools nor downloads dependencies. For checkout-local writes, use an
already-preseeded `CARGO_HOME` under `target/`, direct installed Cargo/Rustc binaries
with their toolchain bin directory on `PATH`, and checkout-local HOME, temporary
and XDG directories. Do not install/update toolchains as part of this workflow.

For 32-bit Windows with an installed `i686-pc-windows-gnu` Rust standard library:

```sh
cargo run --locked --offline -p xtask -- version-dll --target i686-pc-windows-gnu
```

If that target is not installed, an explicit offline core build is supported:

```sh
cargo run --locked --offline -p xtask -- version-dll \
  --target i686-pc-windows-gnu --build-std
```

This requires installed, matching Rust library sources including their `vendor`
directory, and `i686-w64-mingw32-{gcc,dlltool}`. It enables `RUSTC_BOOTSTRAP=1` only
for the child core build (`-Z build-std=core`); no global toolchain or configuration
is changed. An isolated generated package points to the actual runtime source,
not a copied implementation. Its manifest, lockfile, Cargo home, imports, builds
and temporary files stay under `target/version-runtime/i686`; the DLL is
`target/version-runtime/i686/version.dll`. Native library imports use explicit
stdcall byte counts; a supplemental kernel32 import archive supplies LZ helpers
missing from the installed i686 MinGW import library. Core rebuilding is never
implicitly enabled, and `--build-std` is rejected for x64.

`xtask/src/version_dll.rs` reproducibly specifies the default x64 build steps:

1. Build the Windows x64 static archive with `cargo rustc --locked --offline`,
   release mode and `-C panic=abort`, at
   `target/version-runtime/build/x86_64-pc-windows-gnu/release/libmpf_version_runtime.a`.
2. Generate `target/version-runtime/libkernelbase.a` from `kernelbase-imports.def`.
3. Link `target/version-runtime/version.dll` using `version.def`, `-shared
   -nostdlib`, entry point `mpf_version_entry`, automatic exports disabled, and
   kernel32/UCRT. Temporary build files stay in `target/version-runtime/tmp`.

The Windows runtime is `no_std`, with no Rust allocator, TLS or CRT startup;
UCRT supplies C memory primitives. Non-Windows builds exercise host-testable
logic, not a loadable DLL. Windows architectures other than x86 and x86_64 are
rejected. Both supported ABIs are built and exercised by the live oracle.

## Export boundary

`version.def` and `version-i686.def` fix all 16 named exports and ordinals in
Wine source order:

| Ordinals | Exports | Implementation |
| --- | --- | --- |
| 1–8 | `GetFileVersionInfo*`, `GetFileVersionInfoSize*` (A/W, including Ex) | Executable IAT thunks to kernelbase |
| 9–10 | `VerFindFileA/W` | Executable IAT thunks to kernelbase |
| 11–12 | `VerInstallFileA/W` | Raw Rust installers |
| 13–14 | `VerLanguageNameA/W` | PE forwarders to kernel32 |
| 15–16 | `VerQueryValueA/W` | Executable IAT thunks to kernelbase |

The 12 thunks in `src/thunks.rs` are real local executable exports, **not PE
forwarders**: each jumps through its kernelbase IAT slot, preserving Windows
arguments and last-error state. The i686 lane uses stdcall-decorated internal
symbols and disables linker stdcall fixups; public export names remain undecorated. Only the two language exports are PE forwarders. Unit tests parse the pinned Wine `version.spec` snapshot in `tests/data/` to check source order, imports, and forwarders; its Wine 11.22 Git blob SHA-1 is `a3a9955e02c566a6c30ba9fb2700668fbc806d45`.
Explicit imports avoid resolving through this DLL's own export aliases; no
`version.dll` import library is linked. Rust installation still depends on native
heap, ACP conversion, filesystem, version-query and kernel32 LZ/helper APIs.

## Validation evidence

The initial candidate-versus-Wine 11.22 comparison passed 73 observations in
`target/version-runtime-live-oracle/449391`. The expanded comparison passes
103 observations in `target/version-runtime-live-oracle/520609`, with verified
loader paths and an empty `comparison.diff`. Twenty A and ten nonzero-only W
version comparisons cover unsigned MS/LS ordering, file type/subtype flags,
ignored product versions/signatures, an unversioned destination, force-install
bypass and `VIFF_DONTDELETEOLD`. Padded 1628-byte resources exercise the installer's
1000-byte fetch/retry path. Fixtures are copied and updated under `target/`; the
tracked fixture is unchanged.

The current-path regression comparison passes 112 observations in
`target/version-runtime-live-oracle/546640`. Nine long-`curdir` cases establish that
unused paths do not mask source-open, write-protection, mismatch or destination-
delete failures; an A `VIFF_DONTDELETEOLD` control succeeds without using the path.
Eight cases failed before current-path validation was moved to Wine's stale-
delete branch (`target/version-runtime-live-oracle/544358`). W cases never enter
its uninitialized successful-output path.

The latest comparison passes **123 observations**, reproduced in two independent
runs (`target/version-runtime-live-oracle/555710` and `558392`). Eleven added cases
cover explicit SZDD decompression, compressed-filename fallback, read-only source
files and exclusive reopens proving source, temporary and destination handles
are closed. All 81 install calls seed and immediately capture last error; all four
traces match, including preservation of the sentinel on early null-input returns.
The same 123 observations now pass on **both x86 and x64**, with PE machine and
optional-header magic verified for the probe and candidate. Evidence:
`target/version-runtime-live-oracle/863818` (x86) and `864116` (x64). All four traces
agree across architectures. Both use native-only candidate loading; x86 resolves
the Wine oracle explicitly from `SysWOW64`, x64 from `system32`. This establishes
those cases, not complete parity.

Opt in explicitly from the repository root:

```sh
MPF_VERSION_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-version-runtime \
  --test live_runtime_oracle -- --ignored --nocapture
```

For the i686 lane with the offline core build:

```sh
MPF_VERSION_RUNTIME_LIVE=1 \
MPF_VERSION_RUNTIME_TARGET=i686-pc-windows-gnu \
MPF_VERSION_RUNTIME_BUILD_STD=1 \
cargo test --locked --offline -p mpf-version-runtime \
  --test live_runtime_oracle -- --ignored --nocapture
```

Omit `MPF_VERSION_RUNTIME_BUILD_STD` when the i686 Rust target is already installed.
Both lanes use fresh `win64` prefixes; Wine must support 32-bit processes for the
x86 lane. The harness selects architecture-specific MinGW defaults.

The Linux harness requires Wine reporting exactly `wine-11.22`, wineserver, MinGW
GCC/objdump and the build prerequisites above. Executable-only overrides are
`MPF_WINE`, `MPF_WINESERVER`, `MPF_MINGW_GCC` and `MPF_MINGW_OBJDUMP`; the DLL build
itself still finds its MinGW tools on `PATH`. Keep the checkout path short and
ASCII for the probe's ANSI/OFSTRUCT limits.

`tests/data/version-runtime-oracle.c` uses `LoadLibrary`/`GetProcAddress`, not
`-lversion`. `tests/live_runtime_oracle.rs` builds and snapshots the candidate,
uses separate fresh Wine prefixes, requires native-only candidate loading
(`version=n`, no builtin fallback), verifies module paths, and compares complete
traces with only CRLF normalization. Builds, isolated homes/caches, prefixes,
invocations, stdout/stderr and normalized traces stay under `target/`; use the
preseeded checkout-local Cargo home described above. Coverage includes export
classification, A installation/reuse, selected W errors/mismatches, resources,
queries, lookup and language APIs. **W success and W FORCEINSTALL are deliberately
excluded** because Wine reads uninitialized ANSI scratch there.

## Deliberate boundaries and remaining differences

The current contracts are in `src/lib.rs` and `src/install.rs`:

- **W scratch is initialized empty, not converted from the caller's temporary
  name.** Wine also does not take that name as wrapper input, but leaves its ANSI
  allocation uninitialized. Here a successful W install converts an empty string
  (normally reporting one UTF-16 unit); FORCEINSTALL cannot reuse either heap
  garbage or the caller's name. No parity with Wine's success/force garbage is
  claimed. Wine's W mismatch quirks remain: no ANSI temp-name copyback on
  `VIF_TEMPFILE`, and byte-count passthrough on `VIF_BUFFTOOSMALL`.
- **Raw output safety is a caller contract.** A retains Wine's equality check:
  capacity equal to `strlen(temp_tail)` permits a write of that length **plus the
  NUL**. Actual caller backing must include that extra byte; advertised capacity
  alone is insufficient. W knows its private ANSI allocation size and rejects a
  name that would overrun it, including this equality boundary. Pointer validity
  and writable output backing remain the caller's responsibility.
- Joined ANSI paths must fit 259 bytes plus NUL. Unsupported source,
  destination/temp and current paths return `VIF_CANNOTREADSRC`,
  `VIF_CANNOTCREATE` and `VIF_CANNOTDELETECUR`, respectively, rather than reproduce
  Wine's unchecked stack writes. Current-path validation occurs only in the
  stale-delete branch, after destination deletion. An unsupported stale path is
  skipped with `VIF_CANNOTDELETECUR`, and the final move is still attempted.
- Heap allocations retain native flags/sizes but are explicitly zero-initialized
  before Rust reads them, including version buffers after truncated/malformed
  reads. Zero-sized W scratch uses a local empty string for string access. Heap
  garbage behavior is not preserved.
- W rejects overflow of `tmpfilelen * 2` with `VIF_OUTOFMEMORY` instead of UINT
  wraparound. Failed wide-input conversions stop with the affected operation's
  `VIF_CANNOTREADSRC`, `VIF_CANNOTCREATE` or `VIF_CANNOTDELETECUR` (allocation failure
  remains `VIF_OUTOFMEMORY`), rather than passing unusable buffers to A.

These safety choices and the limited live matrix leave the Phase 5 port partial.
Reassess this document and rerun the opt-in comparison when the runtime changes.
