# Native `wmilib.sys` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/wmilib.sys/{main.c,Makefile.in,wmilib.sys.spec}`,
`libs/winecrt0/stub.c`, `tools/winebuild/import.c` and
`dlls/ntdll/loader.c`. Pinned sources live under `target/wine`; the live
oracle checks all six source hashes and the exact spec/Makefile text.

## Scope and status

This is **Wine-stub compatibility, not an actual WMI implementation**.
There is no WMI request processing, event delivery or kernel-driver registration
functionality.
`src/lib.rs`, `wmilib.def` and `wmilib-i686.def` implement the native x86/x64
entry and exception paths. The separate
[portable model](../mpf-wmilib_sys/src/lib.rs) is not a dependency: its omitted
arguments, calling conventions and returned exception records are model
limitations, not omissions from this native runtime.

Both x64 and x86 live suites now pass: each saved run records the standalone
builtin baseline, paired fresh-native comparison and source-derived helper
passing. The x86 lane exercises the PIC runtime under WoW64 with the offline
core rebuild. See [Evidence and limits](#evidence-and-limits) for the current
successful logs; the commands below reproduce those checks.

## Contract ported

- Nonexported `NTSTATUS WINAPI DriverEntry(DRIVER_OBJECT *, UNICODE_STRING *)`
  returns exactly `STATUS_SUCCESS` (`0`), without reading or writing either
  argument, even for null or invalid pointers. The PE entry is
  `mpf_wmilib_entry` on x64 and `_mpf_wmilib_entry@8` on x86; it is not a
  three-argument `BOOL DllMain`.
- Exactly five named, nonforwarded code exports, ordinal base 1:

  | Ordinal | Public PE name |
  | --- | --- |
  | 1 | `DllInitialize` |
  | 2 | `DllUnload` |
  | 3 | `WmiCompleteRequest` |
  | 4 | `WmiFireEvent` |
  | 5 | `WmiSystemControl` |

  Both definitions mark every row `PRIVATE`, affecting import-library policy,
  not name/ordinal lookup. There are no decorated public aliases or exported
  `DriverEntry`/`DllMain`. The Wine spec supplies no signatures for these stubs.
- Every stub calls native `RaiseException(0x80000100, 1, 2, args)`:
  `EXCEPTION_WINE_STUB`, `EXCEPTION_NONCONTINUABLE`, exactly two `ULONG_PTR`
  parameters. They point to persistent NUL-terminated strings: exactly
  `"wmilib.sys"` and the case-sensitive export name in the table. If
  `RaiseException` returns, the stub calls it again with the same payload;
  there is no normal return or guessed x86 argument cleanup.
- Naked assembly avoids Rust abort landing pads on foreign-exception paths.
  x64 reserves 56 bytes for alignment, shadow space and the argument array,
  with SEH metadata; x86 uses the caller's SEH registration chain and PIC
  call/pop-relative addressing for the module string, function string and
  `RaiseException` IAT slot. Only volatile `eax`/`ecx`/`edx` are used as scratch
  registers; nonvolatile registers are preserved. The IAT slot is reread on
  every retry. Metadata inspection alone is not proof of caller unwinding.
- Dependency-free `no_std` staticlib, release panic-abort, no allocator, TLS,
  CRT initialization, logger or `DllMain`. The last-resort panic handler uses
  `ud2`, not the stub exception. Windows architectures other than x86/x64
  are rejected; non-Windows builds expose no native runtime entry points.

## Image and Wine loader contract

`xtask/src/wmilib_sys.rs` links with matching MinGW GCC, `-shared -nostdlib`,
an explicit entry/definition, `--exclude-all-symbols`, no timestamp, and no
x86 stdcall fixups. The image imports only **`KERNEL32.dll!RaiseException`**.
This remains a native OS dependency, not an implementation supplied here;
the reference Makefile's `hal ntoskrnl` list is not a candidate import contract.

The image is unmarked: it has no `Wine builtin DLL` marker. Both section and
file alignment are deliberately **512 bytes**, unlike the builtin's
page-sized **4096-byte section alignment** (builtin file alignment may be
512 or 4096). Native subsystem versions are 5.2 on x64 and 4.0 on x86; OS
version is 4.0. Resources, TLS, delay imports and CLR startup are absent.

This geometry preserves Wine's driver classification, not byte-for-byte PE
identity. In `is_dll_native_subsystem`, native subsystem plus sub-page section
alignment identifies a driver before checking system-DLL imports. A marked
builtin instead qualifies through `LDR_WINE_INTERNAL`. Merely removing the
builtin marker leaves page alignment plus the kernel32 import, causing Wine
to treat it as an ordinary DLL and misinterpret zero `NTSTATUS` as failed
`BOOL` initialization. Returning TRUE would hide that error and violate
`DriverEntry`; this runtime keeps the zero return and fixes classification.

The PE header **does retain `IMAGE_FILE_DLL`** and a nonzero executable entry
RVA. Separately, Wine's loader record has a null `EntryPoint` and clear
`LDR_IMAGE_IS_DLL` (4) and `LDR_DONT_RESOLVE_REFS` (2): a registered, resolved
driver, not an unresolved mapping or a DLL startup callback. Ordinary
`LoadLibraryA` loads it, imports resolve, and the probe calls the PE entry
manually. Repeat loads, thread creation, unloads and reloads must not turn
that entry into `DllMain`.

Sub-page alignment also makes **PIC essential**: Wine's `perform_relocations`
skips base relocations when `SectionAlignment` is below the page size. A PE
base-relocation directory therefore cannot fix absolute x86 image addresses
when the image loads away from its preferred base. The call/pop anchor and
relative module/function/IAT offsets avoid that dependency; x64 uses
RIP-relative addressing.

Before atomic installation, the builder validates machine/optional headers,
sub-page layout and mapping bounds, entry code, exact exports/imports,
x64 stub unwind records and the x86 PIC instruction/table shape. It rejects
x86 base relocations touching executable bytes rather than treating a
relocation directory as proof of rebasing support. It also rejects
pre-existing symlinked inputs/output
ancestors and unsafe aliases, staging Cargo's hard-linked archive into a
private regular file. These checks assume no hostile concurrent path mutation.

## Build

Run from `/home/neo/dev/mustum` with preinstalled tools and any required
workspace dependency cache already seeded under `target/`. This setup keeps
Cargo state, home/XDG state and temporaries inside the repository; it performs
no downloads or toolchain installation:

```sh
mkdir -p target/wmilib-runtime-porting-check/tmp target/wmilib-runtime-porting-check/home target/wmilib-runtime-porting-check/xdg
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/bin:/bin
export RUSTC=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc
export MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo
export CARGO_HOME=/home/neo/dev/mustum/target/version-runtime-live-runner/cargo-home
export CARGO_TARGET_DIR=/home/neo/dev/mustum/target
export HOME=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/home
export XDG_CONFIG_HOME=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/xdg
export XDG_CACHE_HOME=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/xdg
export XDG_DATA_HOME=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/xdg
export XDG_STATE_HOME=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/xdg
export XDG_RUNTIME_DIR=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/xdg
export TMPDIR=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/tmp
export TMP=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/tmp
export TEMP=/home/neo/dev/mustum/target/wmilib-runtime-porting-check/tmp
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1

cargo run --locked --offline -p xtask -- wmilib-sys
cargo run --locked --offline -p xtask -- wmilib-sys --target i686-pc-windows-gnu --build-std
```

Requires Rust supporting naked assembly, installed x64 Windows GNU `core`,
matching MinGW GCC/import libraries and `/usr/bin/timeout`. x86 may omit
`--build-std` if its target `core` is installed. Otherwise the flag rebuilds
only `core` (and required compiler builtins) offline from installed
`library/core` and `library/vendor` sources; missing prerequisites fail rather
than download. The flag is rejected for x64. Shared mechanics in
`xtask/src/version_dll.rs` scope `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and
installed-vendor source replacement to the subprocess. Installed Rust sources
and the workspace lockfile are not rewritten.

Outputs are `target/wmilib-runtime/wmilib.sys` and
`target/wmilib-runtime/i686/wmilib.sys`. Each lane keeps its standalone package,
lockfile, Cargo home, build tree, staging files and temporaries beneath the
same lane directory. Sysroot/build/link bounds are 10/300/60 seconds, with a
five-second kill grace.

## Evidence and limits

The [live oracle](tests/README.md) requires stdout **and diagnostic stderr**
to repeat and match between builtin and freshly built native lanes. Each
131-line trace includes 75 entry matrix cases, 30 stub catches, 10 retry
cases, one positive caller-SEH control and load/thread/unload/reload checks.
After separately verifying the loaded module path, stderr retains exactly
**31 diagnostics on x64** or **62 on x86 WoW64**. Each of the 31 x86 exceptions
logs both dispatches: a 16-hex-digit PC followed by an 8-hex-digit PC. Both
lines are checked and retained; only the ASLR-dependent absolute PCs are
normalized, not caller-module offsets or message text. Baseline mutation
controls bind modified copies read-only over the real installed Wine file before server
startup; a reported path alone is not evidence that Wine consumed those bytes.

| Architecture | Current successful log | Result |
| --- | --- | --- |
| x64 | `target/phase5-runner/wmilib-live-x64-final.log` | Baseline + paired + helper: 3 passed |
| x86 WoW64, offline core rebuild | `target/phase5-runner/wmilib-live-x86-pic.log` | Baseline + paired + helper: 3 passed |

These inspected logs establish matching repeated stdout and diagnostic stderr,
caller SEH/retries, lifecycle checks and corruption controls on both
architectures. They supersede the earlier x86 setup failures; they are saved
evidence, not live suites rerun for this documentation update.

The builder's **10 host regression tests** pass in
`target/phase5-runner/wmilib-pic-host-final-agent.log`, including the x86
call/pop-relative string/IAT shape, stable retry code and rejection of
base relocations in executable bytes. These complement, rather than replace,
the live loading and exception checks. The x86 probe's `dlltool` uses an
absolute in-target `--temp-prefix`, keeping its temporary files out of the
read-only repository working directory; see the [oracle notes](tests/README.md).

No native Windows execution, kernel-mode WMI functionality, ARM support,
exhaustive ABI coverage, ported OS dependencies, workspace-wide validation,
coverage-gate completion or overall Phase 5 completion is claimed.
