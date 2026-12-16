# dsrole.dll native runtime port

**Status: partial.** The x86 and x64 native DLLs match the pinned Wine builtin on the
recorded, bounded observations below. This is not a general compatibility claim:
LSA failure, invalid-memory fault, cleanup and exception/unwind semantics still
need review and targeted differential tests. In particular, the portable Rust
model is not a substitute for the native ABI or for those failure paths.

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
`dsrole.dll` with MinGW, `-nostdlib`, `advapi32` and `kernel32`. It is not a
self-contained LSA or heap implementation: the external `advapi32` imports are
`LsaOpenPolicy`, `LsaQueryInformationPolicy`, `LsaClose`, and `LsaFreeMemory`;
`kernel32` supplies `HeapAlloc`, `HeapFree`, and `DisableThreadLibraryCalls`.
The process heap is read through the TEB self-pointer and PEB, as in the
inspected Wine binaries, rather than imported through `GetProcessHeap`.

Wine's `TRACE` and `FIXME` output is omitted. On policy-open failure Wine's
`TRACE` conditionally evaluates `LsaNtStatusToWinError(NtStatus)` for the log;
the native runtime neither logs nor calls/imports that conversion. The error
returned by dsrole remains `ERROR_OUTOFMEMORY`, not the converted status. Thus
logging and the conversion call are not ported; the conversion can change the
TEB's last NT status when tracing is enabled. The live runs use `WINEDEBUG=-all`.

## Behavior and boundaries

For `DsRoleGetPrimaryDomainInformation(server, level, Buffer)`:

1. `server` is ignored; the LSA policy is always opened locally. A null `Buffer`
   or a level outside 1 through 3 returns `ERROR_INVALID_PARAMETER` (87)
   without writing through `Buffer`. After validation, `*Buffer` is cleared.
   Levels 2 (`DsRoleUpgradeStatus`) and 3 (`DsRoleOperationState`) return
   `ERROR_CALL_NOT_IMPLEMENTED` (120) with the output null.
2. Level 1 zeroes all of `LSA_OBJECT_ATTRIBUTES` and calls
   `LsaOpenPolicy(NULL, ..., POLICY_VIEW_LOCAL_INFORMATION, ...)`. Any nonzero
   status returns `ERROR_OUTOFMEMORY` (14) with the output null; no query,
   close, allocation or LSA buffer free follows that failure.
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
this does not establish equivalence for undefined behavior or fault/unwind
ordering. The pinned Wine source uses its internal inline `lstrlenW` and
`lstrcpyW` without exception handlers (`include/winbase.h`); the assembly
performs direct UTF-16 scan/copy. Fault behavior must be compared, not inferred
from ordinary successful strings.

By contrast, `crates/mpf-dsrole/src/primary_domain.rs` is a separate safe,
owned-value model: it accepts a supplied domain slice and `policy_open` and
`alloc_ok` booleans, has no query-status or raw uninitialized-pointer path,
uses Rust ownership instead of the process heap, and treats an unterminated
slice as ending at its length. Its success/failure model therefore diverges
from Wine's unchecked LSA query and fault behavior; it is not used to prove
native compatibility. The assembly is intended to permit native exceptions to
unwind without Rust panic-abort landing pads, with x64 unwind metadata, but
that intent is not tested proof of exception or cleanup parity.

## Recorded differential evidence

The following are **recorded results from 2026-12-16**, not tests rerun for this
note. See `tests/README.md`, `tests/live_runtime_oracle.rs`, and the independent
C probe in `tests/data/{dsrole-runtime-oracle.c,fault_cases.h}`. Artifacts are
local, ignored build state and may be removed:

- x64: `target/dsrole-runtime-live-oracle/x86_64-pc-windows-gnu-1479828/`.
- x86: `target/dsrole-runtime-live-oracle/i686-pc-windows-gnu-1480287/`.
- For **each architecture**, builtin and freshly built native each ran **two
  separate probe processes of 35 normalized observations**. Each complete
  trace was checked against independent expectations, then builtin and native
  traces compared equal. The eight `probe-{0,1}.stdout` files each have 35
  lines; each `comparison.txt` reports equal traces and zero version resources.
  The host harness was recorded as 8 passed, 1 ignored live test, including a
  real bubblewrap isolation proof.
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
  not real service failures or low-memory tests. x86 export calls additionally
  have stack guards with cdecl negative controls; x64 has no such stdcall test.
- The harness checks PE architecture, export names/ordinals and non-forwarded
  RVAs, import information and actual loaded paths. The builtin prefix image is
  byte-identical to the installed architecture-specific image and has the Wine
  builtin marker; native is an absolute snapshot loaded with `dsrole=n`, builtin
  with `dsrole=b`. Both images independently had an empty PE resource directory
  and no `RT_VERSION`; a separate resource-less control also had none. This is
  more than comparing two missing version resources.
- Valid-level writes through inaccessible output pointers, query failure that
  leaves the slot unwritten or supplies a null/invalid domain, real low memory,
  and exceptions/unwinds through the exports are not covered. Nor do these
  Wine-hosted tests establish behavior on native Windows or other Wine builds.
  `LsaClose`/`LsaFreeMemory` error and fault behavior also remains to be reviewed.

## Reproducing

From the repository root, first follow `tests/README.md` to provision the five
exact pinned files under `target/wine/` (or fetch the five individual files
using its commands). The harness checks their hashes and fails closed. It also
requires Linux, `/usr/bin/bwrap` with unprivileged user/network namespaces,
`/usr/bin/timeout`, Wine and winebuild 11.22, both MinGW toolchains, installed
Wine builtin images under `/usr/lib/wine/{x86_64-windows,i386-windows}/`, and
installed Cargo/rustc binaries. x64 needs the installed Windows target; i686
needs nightly, `rust-src`, an offline build-std cache, and `--build-std`.
`target/version-runtime-live-runner/cargo-home` must contain the offline xtask
build dependencies. Do not use a rustup proxy as the Cargo executable.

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
they must still satisfy the pinned version and image checks. The live test builds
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
and `-w` even on failure; all eight cleanup commands in the recorded four
sessions exited 0. Logs, invocations, source hashes, traces and prefix state are
retained in unique `target/dsrole-runtime-live-oracle/` directories. The sandbox
assumes trusted executables and no adversarial concurrent path replacement.
