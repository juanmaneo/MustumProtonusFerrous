# Native `acledit.dll` porting status

## Scope and status

**Status: partial.** The non-logging API paths are implemented on x86 and x64,
relative to Wine 11.22 `dlls/acledit/{main.c,acledit.spec}` and `libs/winecrt0/{dll_main,stub}.c`.
The loadable DLLs match **113 live observations per DLL per architecture**,
including real caller-side SEH unwinding and the retry-if-`RaiseException`-returns
path. Implementation: `src/lib.rs`, `acledit.def`, and `acledit-i686.def`.

This is **Wine-stub compatibility, not an ACL editor**: no dialogs, ACL mutation,
ownership changes or other ACL UI are implemented by the reference stubs.
Wine's `FIXME` logging/debug-channel plumbing is not implemented; that runtime
behavior gap keeps the component partial. The
[portable model](../mpf-acledit/PORTING.md) is separate and is not a dependency.
The recorded checks do not claim native Windows execution, ARM support, exhaustive
ABI coverage, ported OS dependencies, or global coverage-gate completion.

## Native contract and dependencies

Both DLLs have exactly eight named, nonforwarded PE exports, ordinal base 1,
without decorated public aliases:

| Ordinal | Public PE name | Behavior | Import-library policy |
| --- | --- | --- | --- |
| 1 | `EditAuditInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 2 | `EditOwnerInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 3 | `EditPermissionInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 4 | `FMExtensionProcW` | Ignores arguments; returns `LONG` 0 | Importable |
| 5 | `DllMain` | Returns `BOOL` TRUE; attach behavior below | `PRIVATE` |
| 6 | `SedDiscretionaryAclEditor` | Native Wine-stub exception loop | `PRIVATE` |
| 7 | `SedSystemAclEditor` | Native Wine-stub exception loop | `PRIVATE` |
| 8 | `SedTakeOwnership` | Native Wine-stub exception loop | `PRIVATE` |

`PRIVATE` controls import-library generation, not PE visibility: all eight
exports resolve by name and ordinal. The harness separately checks the candidate
and Wine 11.22 `winebuild --def` definitions for seven `PRIVATE` rows; PE lookup
alone cannot establish that policy. The builder does not promise an import library.

`FMExtensionProcW` uses `LONG WINAPI (HWND, WPARAM, LPARAM)`: 32-bit result,
pointer-width arguments, no dereferences. Exported `DllMain` calls native
`DisableThreadLibraryCalls(module)` only for `DLL_PROCESS_ATTACH`, ignores its
result and always returns TRUE. The nonexported loader entry delegates to it:
`mpf_acledit_entry` on x64, `_mpf_acledit_entry@12` on x86. The x86 definition maps
the two known signatures to internal `@12` symbols without public aliases.

Each unknown-signature stub raises `0x80000100` (`EXCEPTION_WINE_STUB`), flags 1
(`EXCEPTION_NONCONTINUABLE`), with exactly two `ULONG_PTR` parameters: persistent
NUL-terminated pointers to `"acledit.dll"` and the exact export name. If native
`RaiseException` returns, it raises again. Naked assembly keeps the exception path
outside Rust abort landing pads, reads no caller arguments and invents no x86
stdcall byte count or stack cleanup. x64 reserves 56 bytes for shadow space,
parameters and alignment, with SEH directives and `.pdata`/`.xdata`; successful
caller unwinding is established by the live probe, not metadata presence alone.

The dependency-free `no_std` staticlib uses `panic = "abort"`, with no allocator,
TLS, CRT startup or Rust runtime initialization. Its last-resort panic handler
uses `ud2`, not stub exceptions. Non-Windows builds are inert except for host
tests; Windows architectures other than x86/x86_64 are rejected.
`xtask/src/acledit_dll.rs` links via MinGW GCC with `-shared -nostdlib`, an explicit
entry/definition, `--exclude-all-symbols`, and disabled x86 stdcall fixups.
Although the link supplies `-lkernel32 -lucrtbase`, both inspected candidate DLLs
import **only `KERNEL32.dll`: `DisableThreadLibraryCalls` and `RaiseException`**.
These remain native OS dependencies, not ports supplied here. The probes' CRT
imports (including the i686 SEH helper below) are not runtime-DLL dependencies.

## Verified live evidence

| Architecture | Saved run under `target/acledit-runtime-live-oracle/` | Result per DLL |
| --- | --- | --- |
| x64 | `1346916/` | 113 matching observations; 14 module-path proofs |
| x86, offline core rebuild | `1348192/` | 113 matching observations; 14 module-path proofs |

These inspected Wine 11.22 runs have successful build and both probe statuses,
matching candidate snapshots/build outputs, and six empty diffs: `comparison.diff`,
`unwind-comparison.diff`, and each side's `*-expected.diff` and
`*-unwind-expected.diff`. Both sides are checked against independently generated
expectations, not just against each other. Evidence was inspected for this update;
the live lanes were not rerun to write this document.

The original GCC probe (`tests/data/acledit-runtime-oracle.c`) contributes 87 rows:
PE summary, eight export checks, eleven negative lookups, twelve pointer-width FM
cases, twenty-four `DllMain` cases (reversible attach hook, exact module argument,
ignored TRUE/FALSE returns), twelve isolated stub payload/exit pairs, two control
payloads, four control exits and a completion sentinel. Its VEH exits after
inspection; **that probe alone does not prove caller unwinding**. Controls cover
valid native exceptions, rejected unreadable strings, unexpected returns and
bounded child termination. The bad-pointer control uses a constructed record:
Wine's diagnostic path reads strings before VEH, so it is not a claim that native
`RaiseException` safely accepts invalid string pointers.

The separate Clang probe (`tests/data/acledit-unwind-oracle.c`) adds **26 rows**:
**25 real catches/finally/continuations = 24 stub calls + one local control**, plus
a completion sentinel. All six stubs are called by both name and ordinal, each
normally and with a reversible `RaiseException` IAT hook that returns twice, then
raises the real exception on call three (12 retry cases). It never resumes a
noncontinuable exception. Nested `__try`/`__finally` and caller `__except` execute
in one reusable process, not via VEH/`ExitProcess` or `longjmp` on the success path.
Checks cover exact payloads, persistent string pointers after stack clobbering
and again after all catches, restored stack pointer, inner/outer guards, abnormal
finally execution, and continued DLL/process usability (FM and event operations).
The hook verifies unchanged string pointers across retries and restores the IAT.

Each side has **14 module-path proofs across the separate probes**: 13 in the
original probe (parent plus twelve stub children), one in the caller-SEH probe.
Both probe executables and both DLLs are checked for the selected PE machine and
optional header: AMD64/PE32+ (`8664/020b`) or i386/PE32 (`014c/010b`).

## Reproducing the builds

Run from `/home/neo/dev/mustum`, using the installed tools and seeded offline cache
from the saved runs. If relocating, adjust paths to installed tools and a seeded
cache under the new checkout's `target/`; these commands install/download nothing.

```sh
mkdir -p target/acledit-runtime-porting-check/tmp
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/local/bin:/usr/bin:/bin
export RUSTC=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc
export CARGO_HOME=/home/neo/dev/mustum/target/version-runtime-live-runner/cargo-home
export CARGO_TARGET_DIR=/home/neo/dev/mustum/target
export TMPDIR=/home/neo/dev/mustum/target/acledit-runtime-porting-check/tmp
export TMP=/home/neo/dev/mustum/target/acledit-runtime-porting-check/tmp
export TEMP=/home/neo/dev/mustum/target/acledit-runtime-porting-check/tmp
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1

# Default x64 lane; explicit --target x86_64-pc-windows-gnu is also accepted.
cargo run --locked --offline -p xtask -- acledit-dll

# x86 lane, explicitly rebuilding only core from installed sources offline.
cargo run --locked --offline -p xtask -- acledit-dll --target i686-pc-windows-gnu --build-std
```

Requires Rust supporting the naked assembly, installed x64 Windows GNU `core`,
`/usr/bin/timeout`, and matching MinGW GCC/import libraries. i686 may omit
`--build-std` with installed target `core`; otherwise it needs installed Rust
`library/core` and `library/vendor` sources. The flag is rejected for x64.
Standalone packages under `target/` have their own workspace, release panic-abort
profile and lockfile, pointing directly to this source. Shared mechanics in
`xtask/src/version_dll.rs` use the queried installed sysroot's compiler; core
rebuilds scope `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor source
replacement to the subprocess. No installed sources or workspace lockfile are rewritten.

| Lane | DLL | Static archive |
| --- | --- | --- |
| x64 | `target/acledit-runtime/acledit.dll` | `target/acledit-runtime/build/x86_64-pc-windows-gnu/release/libmpf_acledit_runtime.a` |
| x86 | `target/acledit-runtime/i686/acledit.dll` | `target/acledit-runtime/i686/build/i686-pc-windows-gnu/release/libmpf_acledit_runtime.a` |

Packages, Cargo homes and temporaries stay in the lane directories. Sysroot query,
Rust build and link timeouts are 10/300/60 seconds, with five-second kill grace.
Read-only PE inspection:

```sh
x86_64-w64-mingw32-objdump -p target/acledit-runtime/acledit.dll
i686-w64-mingw32-objdump -p target/acledit-runtime/i686/acledit.dll
```

## Live oracle: reproduction and isolation

`tests/live_runtime_oracle.rs` additionally requires Wine/winebuild **11.22**,
`wineserver`, matching MinGW GCC/objdump, Clang (saved runs: **23.1.5**), and
`/usr/bin/bwrap` with user and network namespaces available.
Both sessions use fresh **win64** prefixes; x86 needs new-WoW64 support, not a
`WINEARCH=win32` lane. After the setup above, run in the foreground:

```sh
MPF_ACLEDIT_RUNTIME_LIVE=1 MPF_ACLEDIT_RUNTIME_TARGET=x86_64-pc-windows-gnu cargo test --locked --offline -p mpf-acledit-runtime --test live_runtime_oracle -- --ignored --nocapture

MPF_ACLEDIT_RUNTIME_LIVE=1 MPF_ACLEDIT_RUNTIME_TARGET=i686-pc-windows-gnu MPF_ACLEDIT_RUNTIME_BUILD_STD=1 cargo test --locked --offline -p mpf-acledit-runtime --test live_runtime_oracle -- --ignored --nocapture
```

The live test is ignored by default and requires exactly `MPF_ACLEDIT_RUNTIME_LIVE=1`.
Leave `MPF_ACLEDIT_RUNTIME_BUILD_STD` unset for x64.

| Variable | Meaning/default |
| --- | --- |
| `MPF_ACLEDIT_RUNTIME_TARGET` | Unset: `x86_64-pc-windows-gnu`; other accepted value: `i686-pc-windows-gnu`. |
| `MPF_ACLEDIT_RUNTIME_BUILD_STD` | Unset or exactly `1`; `1` only with i686. |
| `MPF_WINE` / `MPF_WINESERVER` / `MPF_WINEBUILD` | `/usr/bin/wine` / `/usr/bin/wineserver` / `/usr/bin/winebuild`. |
| `MPF_MINGW_GCC` / `MPF_MINGW_OBJDUMP` | Matching `/usr/bin/x86_64-w64-mingw32-{gcc,objdump}` or `/usr/bin/i686-w64-mingw32-{gcc,objdump}`. |
| `MPF_CLANG` | `/usr/bin/clang`; caller-SEH compiler. |
| `MPF_MINGW_OBJCOPY` / `MPF_MINGW_DLLTOOL` | Matching `/usr/bin/i686-w64-mingw32-{objcopy,dlltool}`; needed only by i686 SEH helper. |

Overrides name one executable, not shell arguments. `MPF_MINGW_GCC` selects probe
compilation/linking, not the DLL builder's GCC. The harness invokes its compile-time
`CARGO` path, prepending its directory to `PATH` for the candidate build.

**i686 caller-SEH workaround:** Clang 23.1.5's GNU backend leaves SEH table labels
undefined. The harness preprocesses with `--target=i686-w64-windows-gnu`, then
compiles the `.i` using `--target=i686-pc-windows-msvc` (same Win32 C/stdcall ABI).
Matching `objcopy --remove-section=.sxdata` removes optional MS SafeSEH linker
metadata that GNU ld otherwise places below the image base. A tiny `dlltool`
library imports only `_except_handler3` from `msvcrt.dll`, avoiding UCRT's private
API set; other CRT imports retain MinGW defaults. It patches no SEH registrations,
scope tables, unwind code or native DLL. x64 compiles directly with
`--target=x86_64-w64-windows-gnu`; both helpers use `-fms-extensions` and MinGW linking.

Evidence stays in `target/acledit-runtime-live-oracle/<process-id>/`, with separate
`builtin/` and `candidate/` sessions. Candidate probes load an absolute snapshot
with `WINEDLLOVERRIDES=acledit=n` (**native only**, no fallback); reference probes use
`acledit=b` and `system32`/`syswow64`. Prefix initialization uses builtin policy.
Neither probe statically imports acledit, and every reported module path is checked.
The harness clears child environments and uses mandatory bubblewrap confinement:
read-only host filesystem, writable repository, masked `/run`, and session-local
`/tmp` and `/dev/shm` under `target/`. This contains Wine's fixed `/tmp/.wine-*`
IPC paths; it assumes trusted tools and no adversarial concurrent repository
mutation. HOME, XDG state, temporaries and prefixes stay under `target/`. Child Cargo uses a canonical
caller `CARGO_HOME` under this checkout's `target/`, otherwise the seeded
`target/version-runtime-live-runner/cargo-home`, otherwise a per-run home. Cargo
stays offline and toolchain auto-installation is disabled. Commands, stdout/stderr,
statuses, PE dumps, definitions, traces and full diffs survive failures; only CRLF
is normalized. Timeouts: candidate build 420s, prefix initialization 100s, original
probe 120s, SEH probe 60s, compile/link/helper steps 30s, Wine shutdown 20s, with
three-second kill grace. Original child waits are 8s; timeout control uses 500ms.
Both sessions run `wineserver -k` **and** `-w` on success/failure (`-k` status 1 also
means already stopped). No background-launch procedure is needed.

## Host checks and limits

The last host run passed **5 runtime unit tests and 14 harness tests**; the one
opt-in live test was ignored. Coverage includes layouts, FM/attach behavior,
persistent strings/definitions, lane/PE/PRIVATE checks, independent expected
traces, module proofs, controls, isolation, SEH/retry requirements and helper-build
failure handling. Host tests alone do not execute Windows assembly exception paths.
Dependency-free checks after the setup above (all outputs/temporaries under `target/`):

```sh
/usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-acledit-runtime/src/lib.rs -o target/acledit-runtime-porting-check/runtime-unit-tests
/usr/bin/timeout --kill-after=3s 30s target/acledit-runtime-porting-check/runtime-unit-tests

CARGO_MANIFEST_DIR=/home/neo/dev/mustum/crates/mpf-acledit-runtime CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo /usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-acledit-runtime/tests/live_runtime_oracle.rs -o target/acledit-runtime-porting-check/harness-tests
/usr/bin/timeout --kill-after=3s 30s target/acledit-runtime-porting-check/harness-tests
```

These are focused results, not a workspace-wide test or `cargo xtask coverage` pass.
Coverage mapping and roadmap decisions remain separate from this x86/x64 source
completion statement.
