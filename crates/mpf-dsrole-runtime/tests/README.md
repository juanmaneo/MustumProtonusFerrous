# dsrole Wine 11.22 differential oracle

`live_runtime_oracle.rs` compares the real Wine builtin with a freshly built native
`dsrole.dll`, on x64 or i686. Its independent C probes use no dsrole import
library. The main lane runs two separate 64-row probe processes per prefix;
the diagnostic lane (`data/diagnostics.rs`) runs six separate `WINEDEBUG`
configuration processes per prefix, plus a native-only helper exception probe.
Every normalized trace/message stream is checked against independent
expectations before builtin/native comparison. The host tests also work via
`rustc --test`, independently of building the runtime crate.

## Prerequisites

Linux, `/usr/bin/bwrap` with unprivileged user/network namespaces,
`/usr/bin/timeout`, Wine and winebuild **11.22**, both MinGW toolchains, Clang
with Windows SEH/MS-extension support, and the `cargo xtask dsrole-dll` builder.
The i686 caller-SEH helper additionally requires MinGW `objcopy` and `dlltool`
(see below). Use an installed Cargo executable, not the
rustup proxy. The x64 toolchain needs the installed x64 Windows target; the i686
lane needs a nightly compiler with `rust-src`, the offline build-std cache, and
explicit `--build-std`. The runner uses
`target/version-runtime-live-runner/cargo-home` for the offline xtask build.
`MPF_CARGO`, `MPF_WINE`, `MPF_WINESERVER`, and `MPF_WINEBUILD` select tools.
`MPF_CLANG` defaults to `/usr/bin/clang`; i686-only `MPF_MINGW_OBJCOPY` and
`MPF_MINGW_DLLTOOL` default to `/usr/bin/i686-w64-mingw32-objcopy` and
`/usr/bin/i686-w64-mingw32-dlltool`. The builtin image proof uses the installed
files under `/usr/lib/wine/{x86_64-windows,i386-windows}/dsrole.dll`.

`data/caller_seh.c` is compiled separately with `-fms-extensions -O1` and linked
into the MinGW probe, providing real caller-side SEH rather than a vectored
handler or crash-only check. x64 uses `--target=x86_64-w64-windows-gnu`. For
i686, Clang's GNU SEH backend leaves scope labels unresolved, so the harness
preprocesses with `--target=i686-w64-windows-gnu` and MinGW headers, compiles
with `--target=i686-pc-windows-msvc`, and removes only the optional `.sxdata`
SafeSEH metadata with `objcopy` for GNU ld. `dlltool` creates an import library
for `msvcrt.dll!_except_handler3`; MinGW GCC links it and `seh.o` into the probe.
These extra tool/import requirements apply to the probes, not the native DLL.
The diagnostic lane additionally compiles `data/diagnostics-probe.c` and
`data/diagnostics-fault.c`, sharing `data/diagnostics-helpers.h`; only the latter
links the caller-SEH helper. Their PE audits reject a dsrole import, so the
selected DLL must be loaded dynamically.

The native builder links `-nostdlib -ladvapi32 -lkernel32 -lucrtbase`, but link
flags are not the import inventory. In all four recorded main/diagnostic runs,
the candidate PE tables show:

- Both architectures: `ADVAPI32.dll!{LsaOpenPolicy,LsaQueryInformationPolicy,
  LsaClose,LsaFreeMemory,LsaNtStatusToWinError}` and
  `KERNEL32.dll!{HeapAlloc,HeapFree,DisableThreadLibraryCalls,GetLastError,
  SetLastError,GetModuleHandleW,GetProcAddress}`.
- i686 additionally imports `ucrtbase.dll!memcpy`; x64 has no UCRT import in
  these artifacts. Neither statically imports Wine's debug helpers: they are
  resolved from the loaded `ntdll.dll` at runtime. The builtin's separate
  ntdll/UCRT formatting/environment/stderr imports are not native imports.

The five source files below, not a Wine checkout, are required under
`target/wine/`. The harness verifies the hardcoded SHA-256 for every file, the
exact spec, installed tool versions, and winebuild's architecture-specific
`.def`. The pinned Wine commit is `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.

```sh
mkdir -p target/wine/dlls/dsrole target/wine/include
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dsrole/dsrole.c -o target/wine/dlls/dsrole/dsrole.c
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dsrole/dsrole.spec -o target/wine/dlls/dsrole/dsrole.spec
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dsrole/Makefile.in -o target/wine/dlls/dsrole/Makefile.in
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/include/dsrole.h -o target/wine/include/dsrole.h
curl -fsSL https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/include/ntsecapi.h -o target/wine/include/ntsecapi.h
```

Example foreground commands from the repository root (replace the compiler and
Cargo paths with direct installed toolchain paths):

```sh
CARGO_MANIFEST_DIR="$PWD/crates/mpf-dsrole-runtime" \
CARGO=/absolute/path/to/installed/cargo HOME="$PWD/target" TMPDIR="$PWD/target" \
  /absolute/path/to/installed/rustc --edition=2021 --test \
  crates/mpf-dsrole-runtime/tests/live_runtime_oracle.rs -o target/dsrole-oracle
HOME="$PWD/target" TMPDIR="$PWD/target" target/dsrole-oracle --nocapture
HOME="$PWD/target" TMPDIR="$PWD/target" MPF_DSROLE_RUNTIME_LIVE=1 \
  MPF_CARGO=/absolute/path/to/x64-target/cargo target/dsrole-oracle --ignored --nocapture
HOME="$PWD/target" TMPDIR="$PWD/target" MPF_DSROLE_RUNTIME_LIVE=1 \
  MPF_DSROLE_RUNTIME_TARGET=i686-pc-windows-gnu MPF_DSROLE_RUNTIME_BUILD_STD=1 \
  MPF_CARGO=/absolute/path/to/nightly/cargo target/dsrole-oracle --ignored --nocapture
```

There are **two ignored live tests**:
`native_dsrole_matches_wine_builtin` (main) and
`diagnostics::native_dsrole_diagnostics_match_wine_builtin` (diagnostics).
`--ignored` runs both for the selected architecture. To select just one,
append its full name and `--exact`, for example
`--ignored --exact diagnostics::native_dsrole_diagnostics_match_wine_builtin --nocapture`.
The four diagnostic host tests exercise rejection of mutated observations,
messages/silence, pointer/header metadata and helper exception traces; they do
not launch Wine. The full non-ignored host suite also includes a real bubblewrap
isolation proof.

Every live subprocess is foreground, bounded, and bubblewrapped: read-only host
and repository except `target/`, private network, masked `/run`, target-backed
`/tmp` and `/dev/shm`, and a cleared environment. There is no unconfined Wine
fallback. Each fresh win64/new-WoW64 prefix attempts both bounded `wineserver
-k` and `-w` even after failures. This assumes trusted tools and no adversarial
concurrent replacement of paths. Unique logs and artifacts are kept under
`target/dsrole-runtime-live-oracle/`. A failed build never reuses a stale DLL;
the builtin is still attempted. Native is loaded with an absolute snapshot path
and `dsrole=n`, builtin with `dsrole=b`; the probe reports the actual loaded
path, and the builtin prefix image is checked byte-for-byte against the
installed image and its Wine marker. PE architecture, import table and exact
export name/ordinal/RVA shape are checked.

## Semantics and boundaries

The probe independently queries `PolicyAccountDomainInformation` from LSA and
checks the complete flat domain string and terminator, process-heap allocation
size, offset, flags, role, pointers and GUID. The actual domain and its length
are logged in the per-process stderr, but not compared across fresh prefixes;
only their independently verified relationship to the DLL result is normalized.
It tests null outputs, invalid levels, guarded outputs, inaccessible ignored
server pointers, inaccessible output on invalid levels, levels 2/3, repeated
allocations/frees and `DsRoleFreeMemory(NULL)` against `HeapFree` directly.

Six module-local IAT hooks inject open failure, query failure with a valid fake
buffer, allocation failure and a null PEB process heap. These check zeroed LSA
attributes, output clearing and call order, ignored query status, NUL-based
rather than `UNICODE_STRING.Length` sizing, allocation flags/size, cleanup and
free forwarding. Hooks and original page protections are restored before
unloading. The null heap is restored immediately after the synchronous call;
these are controlled injections, not real low-memory or LSA-service failures.
Normally returning x86 export calls have an EBP-anchored stack guard, with real
cdecl negative controls for both one and three arguments; this stdcall check
does not apply to x64. Exceptional paths instead check caller stack restoration
and guards through the SEH helper on both architectures.

### Expanded caller-SEH and status checks

`data/seh_cases.h` reuses the six module-local IAT hook slots with controlled
results and faults. `data/caller_seh.{c,h}` wraps each expected exception in an
outer `__try`/`__except` and an intervening `__try`/`__finally`. It checks the
exact exception code and payload (read/write operation and address for access
violations; noncontinuable flags and hook payload for injected `0xe0424242`),
one filter/catch/finalizer, `AbnormalTermination()`, no normal return, equal
stack pointers before/after, and intact inner/outer caller guards. A local
raised-exception control checks the helper independently of the DLL.

The recorded x86 and x64 runs cover:

- **Initial output faults:** levels 1–3 with both `PAGE_NOACCESS` and
  `PAGE_READONLY` output slots. The initial clearing write raises an access
  violation at that slot, leaves its sentinel untouched and reaches no hooks.
- **Open status classes:** `0x40000001` (informational), `0x80000005` (warning)
  and `0xc0000001` (failure) all return `ERROR_OUTOFMEMORY`, with output null
  and only the open hook called. The check is nonzero, not just `NT_SUCCESS`.
- **Ignored query/cleanup statuses:** query returns 0 or any of those three
  statuses with a valid written result. Each returns success after
  open/query/close/alloc/release despite `LsaClose` and `LsaFreeMemory`
  returning `0xc0000001`. Allocation failure still releases the query result,
  ignores that release error and returns `ERROR_OUTOFMEMORY` with output null.
- **Five query/read faults:** an explicitly null result on query success and on
  failure; an inaccessible result struct on failure; and a valid result struct
  with an inaccessible or null name buffer on failure. Each raises a read
  access violation at the expected address, with output null, only open/query
  called, and no close/allocation/release. Every query writes its output slot,
  including explicit null: none tests the undefined unwritten-slot path.
- **Copy and late-output faults:** the allocation hook changes the name pointer
  to inaccessible memory after the length scan, or makes the output slot
  read-only after its initial clearing. Both fault after open/query/close/alloc,
  leave output null and do not call LSA release. The probe retains and reclaims
  the mock heap allocation after catching the exception; this is not DLL
  cleanup or leak-freedom.
- **Exceptions in all six imports:** noncontinuable `0xe0424242` raised by
  `LsaOpenPolicy`, `LsaQueryInformationPolicy`, `LsaClose`, `HeapAlloc`,
  `LsaFreeMemory` or `HeapFree` propagates through the relevant export. Expected
  event prefixes are `O`, `OQ`, `OQC`, `OQCA`, `OQCAR` and `F`, with no extra
  cleanup. The get-output slot is null through the allocation hook exception
  and already holds the allocation when the release hook raises; the probe
  reclaims that allocation afterward.

All exception cases above check caller catch/finally/unwind behavior, not just
that the process survives. Hooks and page protections are restored, and the
probe subsequently checks DLL unload/reload.

The pinned installed dsrole binary has **no PE resource directory**. Both
images must independently report an empty directory and no `RT_VERSION`
resources; the separate resource-less control also reports zero. This is an
explicit empty-directory check, not a claim that two missing version resources
alone prove resource parity. If the Wine package supplies a resource directory,
the test fails rather than silently normalizing it away.

### Diagnostic messages, conversion and channel state

`data/diagnostics.rs` supplies strict expectations for the independent
`diagnostics-probe.c`. Each configuration runs in a fresh process and starts
with raw channel flags `ff`. It hooks only the loaded module's `LsaOpenPolicy`,
`LsaNtStatusToWinError` and `HeapFree` IAT slots. Two open calls return
`0xc0000022` after checking cleared output and zeroed attributes. The conversion
hook checks status/output/order and forwards to the **real conversion**, not a
mock status update. A null-free hook isolates logger last-error effects from
`HeapFree(NULL)`. Three invalid get calls also check signed `%d` levels
(`INT_MIN`, -1, 3), null arguments and pre-validation entry logging.

Per process, the configurations expect:

| Case | `WINEDEBUG` | Raw flags after logging | FIXME / TRACE messages | Conversions |
| --- | --- | --- | --- | --- |
| disabled | `-all` | `00` | 0 / 0 | 0 |
| FIXME-only | `-all,fixme+dsrole` | `01` | 5 / 0 | 0 |
| TRACE-only | `-all,trace+dsrole` | `08` | 0 / 3 | 2 |
| dynamic TRACE-disabled | `-all,+dsrole,trace-dsrole` | `ff` | 5 / 0 | 2 |
| dynamic FIXME-disabled | `-all,+dsrole,fixme-dsrole` | `ff` | 0 / 3 | 2 |
| disabled, free first | `-all` | `00` | 0 / 0 | 0 |

The last case primes the channel with `DsRoleFreeMemory(NULL)` before either
get call. These checks distinguish the raw channel guard from effective
backend filtering: INIT-bearing dynamic options retain raw `ff`, so the
failure TRACE's conversion argument is evaluated **before** a suppressing
header call. Testing effective `TRACE_ON` instead would wrongly skip conversion
in the dynamic TRACE-disabled case.

Each failure still returns dsrole `ERROR_OUTOFMEMORY` (14), leaves output null,
and preserves Win32 last-error `0x13579bdf`. With conversion, events are `OT`
and seeded last NT status `0xc0000001` becomes `0xc0000022`; without it, events
are `O` and the seeded NT status remains unchanged. The failure message is
literally `LsaOpenPolicyFailed with NT status 5`: despite its wording it prints
the converted Win32 error (5), not `c0000022`. Entry FIXME text, free TRACE text,
classes, punctuation, newline, order, uppercase fixed-width `%p`, signed `%d`
and unpadded lowercase Windows `%lx` are checked exactly, as is silence.
Only syntactically validated Wine thread prefixes and the independently
reported, canonical output-slot address are normalized; fixed pointer values
and message content are not normalized away. Stderr is read without newline
normalization: probe metadata may use CRLF, but diagnostic records require LF
and a final newline. Unprefixed bodies and every non-metadata, unrecognized
stderr record are rejected, including in silent configurations. Hooks/protections are restored
and the module is unloaded.

The implementation boundary matters: `src/debug_x86.S` and
`src/debug_x86_64.S` own channel guards and native calls, including lazy
`GetModuleHandleW`/`GetProcAddress` resolution of ntdll's `__wine_dbg_header`
and `__wine_dbg_output`. Resolver caches are atomically published, cache a
missing export and preserve Win32 last-error. Header -1 suppresses the body;
Wine's backend handles debug options, effective filtering, prefixes and output.
`src/debug.rs` is **only a bounded 128-byte message formatter**, not an
OS/resolver/backend implementation, and never dereferences caller pointers.
Foreign services, the conversion and faulting caller-memory accesses run in
assembly without surrounding Rust panic-abort frames; x64 has unwind metadata.

### Native-only diagnostic helper exceptions

`diagnostics-fault.c` intercepts the native DLL's helper lookup through its
`GetProcAddress` IAT slot, substituting header/output functions that raise
noncontinuable `0xe0423344`; a conversion hook can raise the same exception.
Five cases per architecture cover header and output exceptions through both
exports, plus conversion through get. Their exact event prefixes are `H`,
`HP`, `HPOT`, `H`, `HP`. Entry-log faults leave the output sentinel untouched;
the conversion fault sees it cleared after the open failure. Each uses the
caller catch/finally helper to check exception payload, abnormal termination,
stack restoration and guards. A local raised-exception control and final
hook/protection restoration/unload complete the strict seven-row trace.

These are **native-only boundary tests**, not builtin/native differential
exception evidence: the builtin does not expose the same helper lookup IAT
boundary. They are separate from the six configurations and their
message/open/conversion totals, and do not test all resolver/backend failures.

### Remaining limitations

The native port remains **partial**, but logging and conditional conversion
are implemented and covered by the diagnostic lane. The main lane alone uses
`WINEDEBUG=-all`. Diagnostics require Wine ntdll's helpers: a missing header
helper disables the native channel; a missing output helper drops the body.
Wine winecrt0's native-Windows stderr/environment-parser fallback is **not
implemented**. Disabled diagnostics without those helpers are not fallback
parity, and native Windows has not been tested. The selected configurations
and native-only exceptions do not cover every option, resolver race/failure or
backend exception.

An LSA query that never writes its output slot leaves Wine's C reading an
indeterminate pointer (undefined behavior). The explicit null/inaccessible
results above are distinct, controlled cases; they do not define an expectation
for an unwritten slot. Nor do the tests cover real LSA-service failures or low
memory, arbitrary invalid pointers/unterminated strings, faults inside real
LSA/heap implementations, every exception/unwind scenario, native Windows, or
other Wine builds. The selected cleanup error returns and hook-raised exceptions
are now tested, but are not proof of all cleanup fault behavior. The separate
safe Rust model is not evidence for native raw-pointer/SEH compatibility.

## Recorded validation (2026-12-16)

These are existing recorded results, inspected against the current test sources;
no host tests, builds or live probes were rerun for this documentation update.
The artifacts are local ignored build state and may be removed.

All directories below are under `target/dsrole-runtime-live-oracle/`:

- Main x64: `main-x86_64-pc-windows-gnu-1618737/`.
- Main x86: `main-i686-pc-windows-gnu-1618784/`.
- Diagnostics x64: `diagnostics-x86_64-pc-windows-gnu-1615063/`.
- Diagnostics x86: `diagnostics-i686-pc-windows-gnu-1618784/`.
- **Main totals:** two architectures × two DLLs × two processes × 64 rows =
  **512 rows in eight processes**, all exit status 0. All `probe-{0,1}.stdout`
  files match independent `expected.trace` before comparison. The 64 rows per
  process include caller-SEH/status cases, hook restoration and loader reload.
- **Diagnostic configuration totals:** two architectures × two DLLs × six
  configurations = **24 processes**, all exit status 0. Together they contain
  **64 messages, 48 injected open calls and 24 conversions**. Every
  `diagnostics-*.stdout` and normalized `.messages` stream matches its
  independently specified `.expected.trace` and `.expected.messages`, including
  empty message streams. The two dynamic cases and TRACE-only case each
  convert twice per DLL/architecture; dynamic TRACE-disabled emits no TRACE.
- **Separate native-only exceptions:** two additional processes, one per
  architecture, each pass five injected helper cases and a local control,
  followed by restoration/unload (seven rows each). These ten cases and two
  controls are not included in the configuration totals or the 512 main rows.
- All four `comparison.txt` files say
  `traces equal; version resources 0: Ok(())`. In all eight builtin/candidate
  sessions, both images and the separate resource-less control reported zero
  version resources, and both kill and wait exited 0 (16 cleanup commands).
  Logs retain source hashes, Clang/objcopy/dlltool and MinGW compile commands
  as applicable, candidate builds, PE dumps, loaded paths, raw/expected/normalized
  diagnostic traces/messages, resource observations and cleanup status.
- In these runs the independently queried domain had seven UTF-16 units
  (`MANJARO`); that observed value is not an expectation.

Final host validation after tightening the diagnostic validator passed **16
host tests with 2 opt-in live tests ignored**. Four new regression tests reject
unprefixed bodies, missing final newlines and CRLF diagnostic mutations while
accepting genuine CRLF probe metadata. All **26 retained raw stdout/stderr
pairs** (24 configuration runs and two helper-fault runs) were replayed through
the tightened validator and passed; this replay did not start Wine. Its
artifacts are under `target/dsrole-validator-fix/`. The combined gameinput,
dsrole and xtask suite passed **150 tests, 6 ignored**, with strict Clippy and
workspace formatting checks clean; logs are under
`target/phase5-final-validation-20261216/`. These checks do not expand the live
behavioral coverage listed above.
