# dsrole.dll native runtime port

**Status: partial.** The x86 and x64 native DLLs match the pinned Wine builtin on the
recorded, bounded observations below, including the caller-SEH fault/unwind
checks and the diagnostic messages, channel filtering and conditional
`LsaNtStatusToWinError`/last-NT-status behavior. This is not a general
compatibility claim: diagnostics depend on Wine's backend, Wine's native-Windows
stderr/environment fallback is not implemented, an unwritten query-output slot
is genuinely undefined in Wine's C, and other failure/host scenarios remain
outside the tested scope. The portable Rust model is not a substitute for the
native ABI or for those failure paths.

## Reference and implementation

The reference is Wine **11.22**, tag `wine-11.22`, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583` (`SOURCES.md`). The relevant
source is `dlls/dsrole/dsrole.c`, `dsrole.spec`, `Makefile.in`, and
`include/{dsrole.h,ntsecapi.h}` at that commit. The live harness pins their
SHA-256 hashes in `tests/data/live.rs` and checks the exact spec and the
architecture-specific `winebuild` definition. The pinned source can be read at
[dsrole.c](https://raw.githubusercontent.com/wine-mirror/wine/9f8c4ae4d35c7ff4153267aba9618c026f5f5583/dlls/dsrole/dsrole.c).

`src/lib.rs` implements the Windows x86/x64 entry points in `global_asm!`;
`dsrole.def` and `dsrole-i686.def` export exactly `DsRoleFreeMemory` at ordinal
1 and `DsRoleGetPrimaryDomainInformation` at ordinal 2. The x86 entry points
use stdcall with 4 and 12 bytes of callee stack cleanup; x64 uses the Windows
x64 ABI. The entry point calls `DisableThreadLibraryCalls` on process attach
and returns true. `xtask/src/dsrole_dll.rs` builds the static library and links
`dsrole.dll` with MinGW, `-nostdlib`, `-ladvapi32 -lkernel32 -lucrtbase`.
It is not a self-contained LSA, heap or diagnostic-backend implementation.
The **actual candidate PE imports in the recorded main and diagnostic runs** are:

- Both architectures, `ADVAPI32.dll`: `LsaOpenPolicy`,
  `LsaQueryInformationPolicy`, `LsaClose`, `LsaFreeMemory`, and
  `LsaNtStatusToWinError`.
- Both architectures, `KERNEL32.dll`: `HeapAlloc`, `HeapFree`,
  `DisableThreadLibraryCalls`, `GetLastError`, `SetLastError`,
  `GetModuleHandleW`, and `GetProcAddress`.
- i686 additionally imports `ucrtbase.dll!memcpy`; x64 has no UCRT import in
  these artifacts despite the link flag. `-nostdlib` does not mean import-free.

The process heap is read through the TEB self-pointer and PEB, as in the
inspected Wine binaries, rather than imported through `GetProcessHeap`.
The Wine debug helpers below are dynamically resolved, not static PE imports.
The installed builtin has a different import table, including
`ntdll.dll!_vsnprintf` and UCRT formatting, environment and stderr functions;
identical import tables are not a compatibility requirement.

### Diagnostics and backend boundary

`src/debug_x86.S` and `src/debug_x86_64.S` implement the `dsrole` channel,
initialized to raw flags `0xff`, with bit `0x01` for FIXME and `0x08` for TRACE.
The get-information entry FIXME runs **before validation or output clearing**;
the free TRACE runs before `HeapFree`. On a nonzero policy-open status, the
failure TRACE first tests the raw channel byte. If its TRACE bit is set, it
calls the real imported `LsaNtStatusToWinError(status)` **before** asking the
backend to emit a header, even if the backend then suppresses the message.
This is not equivalent to guarding conversion with effective `TRACE_ON`:
`WINEDEBUG=-all,+dsrole,trace-dsrole` retains raw `0xff` (including Wine's INIT
bit), converts on each failure, but emits no TRACE messages. A cached disabled
or FIXME-only channel skips conversion. The returned dsrole error remains
`ERROR_OUTOFMEMORY` (14), not the conversion result.

The real advapi32 conversion updates the TEB's last NT status through ntdll.
The diagnostic tests seed `0xc0000001`, inject open status `0xc0000022`, and
observe last NT status change to `0xc0000022` only when conversion runs, while
Win32 last-error stays `0x13579bdf`. Wine's misleading failure text says
`LsaOpenPolicyFailed with NT status 5`: the logged value is converted Win32
`ERROR_ACCESS_DENIED` (5), not the original NTSTATUS.

Assembly lazily resolves `__wine_dbg_header` and `__wine_dbg_output` from the
loaded `ntdll.dll` via `GetModuleHandleW`/`GetProcAddress`. Each helper has an
aligned atomic cache, published with memory `xchg`; a missing export is cached
as sentinel 1 and decoded to null. Lookup saves/restores Win32 last-error.
Wine's backend owns environment-option parsing, effective channel filtering,
header/thread prefixes and output. A header result of -1 suppresses the body.
If the header helper is missing, the assembly disables the channel; if the
output helper is missing, it drops the body. It does **not** implement Wine
winecrt0's native-Windows stderr/environment fallback, so native Windows
without those helpers has disabled diagnostics, not diagnostic parity.

`src/debug.rs` is **only a bounded message formatter**, using a private
128-byte buffer: `%p` is fixed-width uppercase hex without `0x`, `%d` is signed
decimal, and Windows `%lx` is unpadded lowercase 32-bit hex. It does not
dereference caller pointers or implement the resolver, backend or conversion.
OS/resolver calls, Wine helper calls, conversion and faulting caller-memory
accesses are in assembly rather than surrounded by Rust panic-abort frames;
x64 supplies unwind metadata. The native-only helper exception tests below
exercise selected paths through this boundary, not general backend parity.

## Behavior and boundaries

For `DsRoleGetPrimaryDomainInformation(server, level, Buffer)`:

1. `server` is ignored; the LSA policy is always opened locally. A null `Buffer`
   or a level outside 1 through 3 returns `ERROR_INVALID_PARAMETER` (87)
   without writing through `Buffer`. After validation, `*Buffer` is cleared.
   Levels 2 (`DsRoleUpgradeStatus`) and 3 (`DsRoleOperationState`) return
   `ERROR_CALL_NOT_IMPLEMENTED` (120) with the output null.
2. Level 1 zeroes all of `LSA_OBJECT_ATTRIBUTES` and calls
   `LsaOpenPolicy(NULL, ..., POLICY_VIEW_LOCAL_INFORMATION, ...)`. Any nonzero
   status takes the conditional diagnostic/conversion path above, then returns
   `ERROR_OUTOFMEMORY` (14) with the output null; no query, close, allocation
   or LSA buffer free follows that failure, assuming the diagnostics return.
3. On open success the code calls `LsaQueryInformationPolicy` with
   `PolicyAccountDomainInformation` (5), ignores its status, and reads
   `DomainInfo->DomainName.Buffer`. The NUL-terminated UTF-16 name, not
   `UNICODE_STRING.Length`, determines the size and copy. It calculates the
   length before `LsaClose`; the close status is ignored.
4. It allocates a zero-filled process-heap block of
   `sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC) + 2 * (name length + 1)` bytes:
   the struct is 36 bytes on x86 and 48 on x64. On success `MachineRole` is
   `DsRole_RoleStandaloneWorkstation` (0), `DomainNameFlat` points immediately
   after the struct, and the name including its terminator is copied there.
   Flags, DNS and forest pointers, and GUID remain zero. It writes the allocated
   pointer to `*Buffer`, calls `LsaFreeMemory(DomainInfo)`, ignores that status,
   and returns `ERROR_SUCCESS` (0). If allocation fails it writes null, frees
   `DomainInfo`, and returns 14. These descriptions assume the intervening
   pointers and accesses are valid.
5. `DsRoleFreeMemory` forwards even a null pointer to
   `HeapFree(process_heap, 0, buffer)`, ignores the result, and returns no
   value. It does not add a null or heap-validity check.

Wine declares `DomainInfo` **uninitialized** and passes its address to the LSA
query to be written; it does not initialize it or check the query status before
dereferencing it. If a failing LSA implementation does not write that slot,
Wine reads an indeterminate pointer (undefined behavior in C); a failing LSA
could instead write null or a usable pointer. No particular crash, pointer value,
cleanup, or return code is guaranteed. The native assembly likewise leaves its
query output slot uninitialized, ignores the status, and dereferences the slot;
this does not establish equivalence for undefined behavior. The expanded tests
always write the query slot, including explicit null/inaccessible pointers, and
compare their faults and unwind behavior; they do not assign an expectation to
an unwritten slot. The pinned Wine source uses its internal inline `lstrlenW`
and `lstrcpyW` without exception handlers (`include/winbase.h`); the assembly
performs direct UTF-16 scan/copy. The recorded scan/copy fault cases below are
bounded comparisons, not a guarantee for arbitrary invalid memory.

By contrast, `crates/mpf-dsrole/src/primary_domain.rs` is a separate safe,
owned-value model: it accepts a supplied domain slice and `policy_open` and
`alloc_ok` booleans, has no query-status or raw uninitialized-pointer path,
uses Rust ownership instead of the process heap, and treats an unterminated
slice as ending at its length. Its success/failure model therefore diverges
from Wine's unchecked LSA query and fault behavior; it is not used to prove
native compatibility. The assembly permits native exceptions to unwind without
Rust panic-abort landing pads, with x64 unwind metadata. The caller-SEH tests
below now provide differential evidence for the selected exception, cleanup
sequence and unwind paths, not proof of general exception/cleanup parity.

## Recorded differential evidence

The following are **recorded results from 2026-12-16**, not tests rerun for this
note. See `tests/README.md`, `tests/live_runtime_oracle.rs`, and the independent
C probe in `tests/data/{dsrole-runtime-oracle.c,fault_cases.h,seh_cases.h}`, the
separately compiled `tests/data/caller_seh.{c,h}` helper, and the diagnostic
suite in `tests/data/diagnostics.rs` with
`diagnostics-{probe.c,fault.c,helpers.h}`. Artifacts are local, ignored build
state and may be removed. All four directories are under
`target/dsrole-runtime-live-oracle/`:

- Main x64: `main-x86_64-pc-windows-gnu-1618737/`.
- Main x86: `main-i686-pc-windows-gnu-1618784/`.
- Diagnostics x64: `diagnostics-x86_64-pc-windows-gnu-1615063/`.
- Diagnostics x86: `diagnostics-i686-pc-windows-gnu-1618784/`.
- For the **main lane on each architecture**, builtin and freshly built native
  each ran **two separate probe processes of 64 normalized observations**:
  eight processes and **512 main rows total**. Every complete trace matched
  independent expectations before builtin/native comparison. All eight
  `probe-{0,1}.stdout` files have 64 lines and exit status 0. Each main and
  diagnostic `comparison.txt` reports
  `traces equal; version resources 0: Ok(())`.
- Each probe independently opens and queries LSA, verifies its complete domain
  name and terminator against the result, and checks the layout, allocation
  size, zero fields, process heap and repeated frees. The domain and length
  are logged per process but normalized across prefixes only after those checks;
  `MANJARO` (seven UTF-16 units) was observed, not hardcoded as an expectation.
  Tests also cover null outputs, invalid levels and untouched guarded outputs,
  inaccessible ignored server pointers, inaccessible outputs for invalid levels,
  levels 2/3, and null free compared directly with `HeapFree`.
- Six module-local IAT hooks inject open failure, failed query **with a valid
  fake result**, allocation failure, and a null PEB heap. They check output
  clearing, zeroed attributes, call order, ignored query status, NUL-based size
  despite a zero `Length`, cleanup and heap-free forwarding. Hooks, protection
  and the temporarily null heap are restored. These are controlled injections,
  not real service failures or low-memory tests. Normally returning x86 export
  calls additionally have stack guards with one- and three-argument cdecl
  negative controls; x64 has no such stdcall test.
- The expanded status matrix rejects informational, warning and failure open
  statuses (all nonzero) with output null and no cleanup. Query success,
  informational, warning and failure statuses are all ignored when the query
  supplies a valid result. Injected `LsaClose` and `LsaFreeMemory` error returns
  are ignored, including the release error after allocation failure.
- Real caller-side `__try`/`__except` and an intervening `__finally` verify
  exception code/payload, exactly one filter/catch/finalizer, abnormal
  termination, no normal return, restored stack pointer and intact caller
  guards, with a local raised-exception control. On both architectures:
  - Levels 1–3 with `PAGE_NOACCESS` or `PAGE_READONLY` output slots fault on
    the initial write, preserve the sentinel and make no hooked calls.
  - An explicitly null query result on success or failure, an inaccessible
    result struct, and inaccessible or null name buffers fault on reads after
    open/query, with output null and no close/allocation/release. Every query
    writes its slot; these are not the undefined unwritten-slot case.
  - Changing the name buffer to inaccessible memory after the length scan
    faults during copying; making the output slot read-only in the allocation
    hook faults on the later output write. Both reach open/query/close/alloc
    but not LSA release; the probe reclaims the retained mock allocation,
    rather than claiming the DLL cleaned it up.
  - Noncontinuable `0xe0424242` exceptions raised in each of the six hooks
    (`LsaOpenPolicy`, `LsaQueryInformationPolicy`, `LsaClose`, `HeapAlloc`,
    `LsaFreeMemory`, `HeapFree`) propagate through the exports with the expected
    event prefix and output state, without extra cleanup calls. The output is
    already published when the release hook raises. Hooks/protections are
    restored and the DLL unloads/reloads afterward.
- The harness checks PE architecture, export names/ordinals and non-forwarded
  RVAs, import information and actual loaded paths. The builtin prefix image is
  byte-identical to the installed architecture-specific image and has the Wine
  builtin marker; native is an absolute snapshot loaded with `dsrole=n`, builtin
  with `dsrole=b`. Both images independently had an empty PE resource directory
  and no `RT_VERSION`; a separate resource-less control also had none. This is
  more than comparing two missing version resources.
- The **diagnostic lane** runs six configurations per DLL per architecture:
  disabled, FIXME-only, TRACE-only, dynamic TRACE-disabled, dynamic
  FIXME-disabled, and disabled with free first. That is **24 configuration
  processes, 64 messages, 48 injected open calls and 24 conversions total**.
  Each process makes two failing opens; only TRACE-only and the two dynamic
  cases convert (twice each). Exact messages/order or silence, raw channel
  flags, converted value, output clearing, hook order, last NT status and
  preserved Win32 last-error match independent expectations, then builtin and
  native compare equal. Only validated Wine thread prefixes and the separately
  reported output-slot address are normalized. Invalid get calls also check
  signed levels and that the entry FIXME precedes validation.
- **Separately**, one native-only `diagnostics-fault` process per architecture
  passes five helper exception cases: header/output exceptions through get and
  free, and a conversion exception through get. Each also runs a local SEH
  control. The strict seven-row trace checks caller catch/finally, stack guards,
  event order and untouched output for entry-log faults versus cleared output
  for conversion faults, then hook restoration/unload. These ten injected
  cases plus two controls are **not** builtin/native differential evidence and
  are excluded from the configuration/message/open/conversion totals above;
  the builtin does not expose the same helper lookup IAT boundary.
- Still outside the evidence: an unwritten/indeterminate query slot, real
  LSA-service failures or low memory, arbitrary invalid pointers/unterminated
  strings and faults inside real LSA/heap implementations, other exception or
  unwind scenarios, native Windows and other Wine builds. The main lane uses
  `WINEDEBUG=-all`; the separate diagnostic lane now covers the selected
  conditional conversion and last-NT-status behavior. Neither it nor the
  native-only helper tests cover every debug option, resolver race/failure or
  backend exception. Wine's native-Windows stderr/environment fallback remains
  unimplemented, so the overall port stays partial.

## Reproducing

From the repository root, first follow `tests/README.md` to provision the five
exact pinned files under `target/wine/` (or fetch the five individual files
using its commands). The harness checks their hashes and fails closed. It also
requires Linux, `/usr/bin/bwrap` with unprivileged user/network namespaces,
`/usr/bin/timeout`, Wine and winebuild 11.22, both MinGW toolchains, Clang with
Windows SEH/MS-extension support, installed Wine builtin images under
`/usr/lib/wine/{x86_64-windows,i386-windows}/`, and installed Cargo/rustc binaries.
The caller-SEH helper uses Clang's GNU Windows target on x64. On i686 it is
preprocessed with MinGW headers, compiled with Clang's MSVC target, then needs
`i686-w64-mingw32-objcopy` to remove only `.sxdata` SafeSEH metadata and
`i686-w64-mingw32-dlltool` to generate an `msvcrt.dll!_except_handler3` import
library for the MinGW link. These are probe-build requirements, not new imports
in the native dsrole DLL. x64 needs the installed Windows target; i686
needs nightly, `rust-src`, an offline build-std cache, and `--build-std`.
`target/version-runtime-live-runner/cargo-home` must contain the offline xtask
build dependencies. Do not use a rustup proxy as the Cargo executable.

The harness has two ignored live tests: `native_dsrole_matches_wine_builtin`
(main) and `diagnostics::native_dsrole_diagnostics_match_wine_builtin`
(diagnostics). `--ignored` below runs both; add a test-name filter to select
one. The diagnostic module also has four non-live mutation/validation tests.

These are direct paths used on the recorded host; substitute your installed
absolute toolchain paths if different:

```sh
CARGO_MANIFEST_DIR="$PWD/crates/mpf-dsrole-runtime" \
CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
HOME="$PWD/target" TMPDIR="$PWD/target" \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc \
  --edition=2021 --test crates/mpf-dsrole-runtime/tests/live_runtime_oracle.rs \
  -o target/dsrole-oracle
HOME="$PWD/target" TMPDIR="$PWD/target" target/dsrole-oracle --nocapture
HOME="$PWD/target" TMPDIR="$PWD/target" MPF_DSROLE_RUNTIME_LIVE=1 \
  MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  target/dsrole-oracle --ignored --nocapture
HOME="$PWD/target" TMPDIR="$PWD/target" MPF_DSROLE_RUNTIME_LIVE=1 \
  MPF_DSROLE_RUNTIME_TARGET=i686-pc-windows-gnu MPF_DSROLE_RUNTIME_BUILD_STD=1 \
  MPF_CARGO=/home/neo/.rustup/toolchains/nightly-x86_64-unknown-linux-gnu/bin/cargo \
  target/dsrole-oracle --ignored --nocapture
```

`MPF_WINE`, `MPF_WINESERVER`, and `MPF_WINEBUILD` can select alternate tools;
they must still satisfy the pinned version and image checks. `MPF_CLANG` defaults
to `/usr/bin/clang`; the i686-only `MPF_MINGW_OBJCOPY` and `MPF_MINGW_DLLTOOL`
default to `/usr/bin/i686-w64-mingw32-{objcopy,dlltool}`. The live test builds
via `cargo run --locked --offline -p xtask -- dsrole-dll`, adding
`--target i686-pc-windows-gnu --build-std` for x86. A failed build never loads a
stale candidate; the builtin is still attempted.

**Target and sandbox state:** these commands create or modify build artifacts,
logs, temporary files and fresh Wine prefixes under `target/`; they are not
read-only. Each foreground subprocess is bounded by `timeout` and mandatory
`bwrap`: `/` and the repository are read-only except a writable `target/` bind;
`/tmp` and `/dev/shm` are target-backed, `/run` is masked, the environment is
cleared, user/network namespaces are isolated, and capabilities are dropped.
There is no unconfined fallback. Each session attempts bounded `wineserver -k`
and `-w` even on failure; all 16 cleanup commands in the eight sessions across
the four recorded main/diagnostic directories exited 0. Logs, invocations,
source hashes, traces and prefix state are
retained in unique `target/dsrole-runtime-live-oracle/` directories. The sandbox
assumes trusted executables and no adversarial concurrent path replacement.
