# Native `acledit.dll` porting status

## Scope and status

The native x86/x64 runtime and standalone DLL build are implemented. Overall
port status remains **partial, pending final review and real caller SEH-unwind
validation**. The current live oracle proves native exception delivery and
payloads, not unwinding into a caller's SEH handler.

This crate follows Wine 11.22 `dlls/acledit/main.c`,
`dlls/acledit/acledit.spec`, and the relevant behavior of
`libs/winecrt0/{dll_main,stub}.c`. Its implementation is in
`crates/mpf-acledit-runtime/src/lib.rs`; its PE contracts are in
`acledit.def` and `acledit-i686.def` beside this document.

This is Wine-stub compatibility, **not an ACL editor implementation**. It adds no
dialogs, ACL mutation, ownership changes, or other UI functionality beyond the
reference stubs. Wine's `FIXME` diagnostic/debug-channel plumbing is omitted;
that diagnostic is not an API implementation or part of the compared contract.

`crates/mpf-acledit` is a separate portable model. This runtime does not depend
on it and does not substitute model return values for native exceptions. Nor
does this DLL establish that any of its external Windows dependencies have been
ported elsewhere in this repository.

## Export and behavior contract

Both architectures have exactly eight named, nonforwarded PE exports, ordinal
base 1, with no extra decorated aliases:

| Ordinal | Public PE name | Behavior | Import-library policy |
| --- | --- | --- | --- |
| 1 | `EditAuditInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 2 | `EditOwnerInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 3 | `EditPermissionInfo` | Native Wine-stub exception loop | `PRIVATE` |
| 4 | `FMExtensionProcW` | Ignores arguments; returns `LONG` 0 | Importable |
| 5 | `DllMain` | Returns `BOOL` TRUE; see below | `PRIVATE` |
| 6 | `SedDiscretionaryAclEditor` | Native Wine-stub exception loop | `PRIVATE` |
| 7 | `SedSystemAclEditor` | Native Wine-stub exception loop | `PRIVATE` |
| 8 | `SedTakeOwnership` | Native Wine-stub exception loop | `PRIVATE` |

`PRIVATE` is definition-file/import-library policy, not a PE visibility flag.
All eight entries remain available through `GetProcAddress` by name and ordinal;
only `FMExtensionProcW` is eligible for inclusion in an import library generated
with this policy. The DLL build does not itself promise an import-library
artifact. The live harness separately audits the candidate definition and the
installed Wine 11.22 `winebuild --def` output because PE lookup cannot prove
`PRIVATE` policy.

`FMExtensionProcW` uses the Windows system ABI and the signature
`LONG WINAPI (HWND, WPARAM, LPARAM)`: its result is 32-bit, while its arguments
are pointer-width where appropriate. It dereferences none of them.

The exported `DllMain` calls the native `DisableThreadLibraryCalls(module)` only
for `DLL_PROCESS_ATTACH` (reason 1), ignores that function's result, and returns
TRUE for every reason. The nonexported loader-entry symbol delegates to the same
implementation: `mpf_acledit_entry` on x64, `_mpf_acledit_entry@12` on x86.
The x86 definition maps the known `FMExtensionProcW` and `DllMain` signatures to
internal `@12` symbols without exposing decorated public names.

Each of the six unknown-signature exports calls the real imported
`RaiseException` with:

- code `0x80000100` (`EXCEPTION_WINE_STUB`);
- flags 1 (`EXCEPTION_NONCONTINUABLE`);
- exactly two `ULONG_PTR` parameters: persistent pointers to NUL-terminated
  `"acledit.dll"` and the exact public function name.

If `RaiseException` returns, the stub raises again. This is not a Rust panic,
error return, or simulated exception record. The stubs are nonreturning naked
assembly, read no caller arguments, and invent no x86 stdcall argument-byte
count or stack cleanup. Keeping the raising path outside Rust-generated frames
avoids Rust abort landing pads. The x64 code reserves 56 bytes for shadow space,
parameters and alignment, with `.seh_proc`, `.seh_stackalloc` and associated
unwind directives; the built DLL has `.pdata`/`.xdata` entries for these stubs.
**Metadata presence alone is not evidence of successful caller unwinding.**

## Runtime and link boundary

The Windows library is a dependency-free `no_std` Rust `staticlib`, built with
`panic = "abort"`. It has no allocator, TLS, CRT startup, Rust runtime
initialization, or portable-model dependency. The panic handler is a last-resort
`ud2` for implementation bugs, not the stub exception mechanism. Non-Windows
builds are inert except for host unit tests. Windows architectures other than
x86 and x86_64 are rejected.

`xtask/src/acledit_dll.rs` links the archive with MinGW GCC, `-shared`,
`-nostdlib`, an explicit entry point and definition file, and
`--exclude-all-symbols`. The x86 link also disables stdcall fixups. The link
passes `-lkernel32 -lucrtbase`, but inspection of both completed DLLs shows only
`KERNEL32.dll` imports, exactly:

- `DisableThreadLibraryCalls`;
- `RaiseException`.

There is no UCRT import in either runtime binary: supplying `-lucrtbase` does
not mean it is used. The C oracle executable has its own CRT imports; it is not
the runtime DLL. These native OS imports remain external dependencies.

## Reproducing the builds

Run the following from `/home/neo/dev/mustum`. The paths below name the installed
toolchain and existing offline Cargo cache used by the saved runs. If relocating
the checkout, use corresponding already-installed tools and an already-seeded
cache under the new checkout's `target/`; these commands do not install tools or
fetch dependencies.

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

Requirements are an installed Rust toolchain supporting the source's naked
assembly, x64 Windows GNU `core`, `/usr/bin/timeout`, and the matching
`x86_64-w64-mingw32-gcc`/`i686-w64-mingw32-gcc` toolchains and import libraries.
The i686 lane can omit `--build-std` if its target `core` is already installed.
Otherwise `--build-std` requires installed Rust `library/core` and
`library/vendor` sources; it does not download missing components. That flag is
rejected for x64.

Both lanes generate standalone packages under `target/`, with their own
`[workspace]`, release panic-abort profile and lockfile, pointing directly to the
real runtime source rather than copying it. The shared build mechanics in
`xtask/src/version_dll.rs` use the queried installed sysroot's compiler directly.
The optional core rebuild scopes `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
Cargo's installed-vendor source replacement to that subprocess only. Neither
lane rewrites installed Rust sources or the repository workspace lockfile.

| Lane | DLL output | Static archive |
| --- | --- | --- |
| x64 | `target/acledit-runtime/acledit.dll` | `target/acledit-runtime/build/x86_64-pc-windows-gnu/release/libmpf_acledit_runtime.a` |
| x86 | `target/acledit-runtime/i686/acledit.dll` | `target/acledit-runtime/i686/build/i686-pc-windows-gnu/release/libmpf_acledit_runtime.a` |

Generated packages, Cargo homes and temporaries also stay in their respective
`target/acledit-runtime/` lane directories. The builder bounds the sysroot query,
Rust build and link to 10, 300 and 60 seconds respectively, with a five-second
kill grace period. Standalone PE inspection is read-only:

```sh
x86_64-w64-mingw32-objdump -p target/acledit-runtime/acledit.dll
i686-w64-mingw32-objdump -p target/acledit-runtime/i686/acledit.dll
```

## Live oracle: commands and isolation

The Linux harness is
`crates/mpf-acledit-runtime/tests/live_runtime_oracle.rs`; the native probe is
`tests/data/acledit-runtime-oracle.c` in this crate. In addition to the build
requirements, it needs Wine **11.22**, matching `winebuild` **11.22**,
`wineserver`, architecture-matched MinGW GCC/objdump, and Wine's new-WoW64 support
for the x86 probe. Both sessions use fresh **win64** prefixes, including x86;
this is not a `WINEARCH=win32` lane.

With the setup above, run each lane in the foreground:

```sh
MPF_ACLEDIT_RUNTIME_LIVE=1 MPF_ACLEDIT_RUNTIME_TARGET=x86_64-pc-windows-gnu cargo test --locked --offline -p mpf-acledit-runtime --test live_runtime_oracle -- --ignored --nocapture

MPF_ACLEDIT_RUNTIME_LIVE=1 MPF_ACLEDIT_RUNTIME_TARGET=i686-pc-windows-gnu MPF_ACLEDIT_RUNTIME_BUILD_STD=1 cargo test --locked --offline -p mpf-acledit-runtime --test live_runtime_oracle -- --ignored --nocapture
```

Leave `MPF_ACLEDIT_RUNTIME_BUILD_STD` unset for x64. The live test is ignored by
default and requires the exact opt-in `MPF_ACLEDIT_RUNTIME_LIVE=1`.

| Variable | Meaning/default |
| --- | --- |
| `MPF_ACLEDIT_RUNTIME_TARGET` | Unset means `x86_64-pc-windows-gnu`; the other accepted value is `i686-pc-windows-gnu`. |
| `MPF_ACLEDIT_RUNTIME_BUILD_STD` | Unset or exactly `1`; `1` is valid only with the i686 target. |
| `MPF_WINE` | One executable; default `/usr/local/bin/wine`. |
| `MPF_WINESERVER` | One executable; default `/usr/bin/wineserver`. |
| `MPF_WINEBUILD` | One executable; default `/usr/bin/winebuild`. |
| `MPF_MINGW_GCC` | Probe compiler; default `/usr/bin/x86_64-w64-mingw32-gcc` or `/usr/bin/i686-w64-mingw32-gcc`. |
| `MPF_MINGW_OBJDUMP` | PE inspector; default matching `/usr/bin/x86_64-w64-mingw32-objdump` or `/usr/bin/i686-w64-mingw32-objdump`. |

Executable overrides are not shell argument strings. In particular,
`MPF_MINGW_GCC` changes the probe compiler, not the DLL builder's selected GCC.
The harness invokes the Cargo path embedded at harness compile time (`CARGO`),
prepending its directory to `PATH` for the candidate build.

Each invocation saves evidence under
`target/acledit-runtime-live-oracle/<process-id>/`, with separate `builtin/` and
`candidate/` sessions. It snapshots the candidate DLL, loads it by absolute
path with `WINEDLLOVERRIDES=acledit=n` (**native only**, no builtin fallback), and
checks all 13 reported module paths against the requested DLL. The reference
uses `acledit=b` and the architecture-appropriate `system32` or `syswow64`
builtin. Prefix initialization uses builtin policy in both sessions. The probe
has no static `acledit.dll` import, and PE machine/optional-header checks cover
the probe and both DLLs: AMD64/PE32+ (`8664/020b`) or i386/PE32 (`014c/010b`).

The harness clears inherited Wine/XDG variables and display/session settings,
then places HOME, XDG state, temporaries and Wine prefixes under `target/`.
Its child Cargo home uses a canonical caller `CARGO_HOME` under this checkout's
`target/`, otherwise the preseeded `target/version-runtime-live-runner/cargo-home`
if present, otherwise a per-run Cargo home. Cargo remains offline and toolchain
auto-installation is disabled. Commands, stdout, stderr, statuses, PE dumps,
definition snapshots, normalized traces and full comparison/expected diffs are
retained, including partial output on failure. Only CRLF is normalized in traces.

Commands are timeout-bounded: candidate build 420 seconds, prefix initialization
100, probe 120, and each Wine shutdown command 20, with a three-second kill grace
period. Each normal child probe has an eight-second wait; the timeout control
uses 500 ms and verifies termination. Both Wine sessions run `wineserver -k`
**and** `-w` on success or failure; `-k` status 1 also means already stopped.
There is no separate background-launch command in this procedure.

## Verified evidence and limits

Saved passing Wine 11.22 evidence inspected for this document:

| Architecture | Saved run | Result |
| --- | --- | --- |
| x64 | `target/acledit-runtime-live-oracle/1161587/` | 87 observations matched; native-only candidate load proven. |
| x86, offline core rebuild | `target/acledit-runtime-live-oracle/1181213/` | 87 observations matched; native-only candidate load proven. |

Both saved runs have successful build and probe statuses, 87 rows in each
normalized trace, 13 module-load proofs per side, and empty `comparison.diff`,
`builtin-expected.diff` and `candidate-expected.diff`. Their candidate snapshots
match the corresponding completed build outputs. Static inspection confirms
the eight exports and two kernel32 imports; the saved Wine-generated and
candidate definitions confirm seven `PRIVATE` rows. These are inspected prior
live-run results, not a claim that the live oracle was rerun while writing this
document.

The 87 observations per architecture comprise:

- one PE-table summary, eight name/ordinal/RVA agreement checks and eleven
  negative lookups (eight names and three ordinals);
- twelve pointer-width `FMExtensionProcW` argument cases;
- twenty-four exported `DllMain` cases, using a reversible IAT hook to observe
  attach-only `DisableThreadLibraryCalls`, its exact module argument, and ignored
  TRUE/FALSE results;
- twelve isolated stub calls (six exports, each by name and ordinal), each with
  a checked payload and child exit: twenty-four rows;
- two control payload rows, four control exits and a completion sentinel.

Controls exercise a valid native exception, rejected unreadable string
pointers, an unexpectedly returning call, and child timeout/termination. The
malformed-pointer control deliberately invokes the filter with a constructed
record because Wine's own diagnostic path reads stub strings before VEH; it is
not evidence that `RaiseException` safely accepts invalid string pointers.
Actual stub calls and the valid control do raise native exceptions.

The current probe installs a vectored exception handler and calls `ExitProcess`
from it after inspecting a stub exception. It never resumes the noncontinuable
exception. Therefore it **does not exercise stack unwinding into a real caller
SEH handler**, on either architecture. x64 unwind metadata exists in source and
the PE image, but real caller SEH search/unwind behavior still needs a dedicated
probe and final review. The retry-if-`RaiseException`-returns loop is established
by the implementation, not exercised by this exiting VEH probe. No native
Windows execution or global coverage-gate pass is claimed.

## Host checks

Five runtime unit tests and nine ordinary harness tests passed when documenting
this state; the one opt-in live test was ignored in the host run. Runtime tests
cover scalar/argument layouts, ignored FM arguments, entry/export attach
behavior, persistent exception-string metadata and both exact definition tables.
Harness tests cover lane options, independently expected traces, PRIVATE policy,
PE rejection, module-path proofs, control requirements, normalization/full diffs,
command isolation and probe safety mechanisms. Host tests do not execute the
Windows naked-assembly exception paths.

These are the dependency-free host checks used, after the setup above; all
compiler outputs and temporaries stay under `target/`:

```sh
/usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-acledit-runtime/src/lib.rs -o target/acledit-runtime-porting-check/runtime-unit-tests
/usr/bin/timeout --kill-after=3s 30s target/acledit-runtime-porting-check/runtime-unit-tests

CARGO_MANIFEST_DIR=/home/neo/dev/mustum/crates/mpf-acledit-runtime CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo /usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-acledit-runtime/tests/live_runtime_oracle.rs -o target/acledit-runtime-porting-check/harness-tests
/usr/bin/timeout --kill-after=3s 30s target/acledit-runtime-porting-check/harness-tests
```

These focused results are not exhaustive ABI coverage, a workspace-wide test
result, or a claim that `cargo xtask coverage` passes. Portable-model porting
notes, roadmap status and coverage mapping are maintained separately; they are
not changed by this runtime document.
