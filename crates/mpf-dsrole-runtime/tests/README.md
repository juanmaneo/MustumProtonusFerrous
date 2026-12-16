# dsrole Wine 11.22 differential oracle

`live_runtime_oracle.rs` compares the real Wine builtin with a freshly built native
`dsrole.dll`, on x64 or i686. The independent C probe uses no dsrole import
library. It verifies every normalized trace against its own expectations before
comparing the two DLLs, and runs each probe in two separate processes per prefix.
The host tests also work via `rustc --test` before the runtime crate exists.

## Prerequisites

Linux, `/usr/bin/bwrap` with unprivileged user/network namespaces,
`/usr/bin/timeout`, Wine and winebuild **11.22**, both MinGW toolchains and the
`cargo xtask dsrole-dll` builder. Use an installed Cargo executable, not the
rustup proxy. The x64 toolchain needs the installed x64 Windows target; the i686
lane needs a nightly compiler with `rust-src`, the offline build-std cache, and
explicit `--build-std`. The runner uses
`target/version-runtime-live-runner/cargo-home` for the offline xtask build.
`MPF_CARGO`, `MPF_WINE`, `MPF_WINESERVER`, and `MPF_WINEBUILD` select tools.
The builtin image proof uses the installed files under
`/usr/lib/wine/{x86_64-windows,i386-windows}/dsrole.dll`.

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
On x86 all export calls have an EBP-anchored stack guard, with a real cdecl
negative controls for both one and three arguments; this distinction does not apply to x64.

The pinned installed dsrole binary has **no PE resource directory**. Both
images must independently report an empty directory and no `RT_VERSION`
resources; the separate resource-less control also reports zero. This is an
explicit empty-directory check, not a claim that two missing version resources
alone prove resource parity. If the Wine package supplies a resource directory,
the test fails rather than silently normalizing it away. The probe does not
exercise valid-level writes through inaccessible output pointers or crash paths
from a failed LSA query returning a null domain buffer.

## Recorded validation (2026-12-16)

- Host harness: 8 passed, 1 live test ignored, including a real sandbox proof.
- x64: `target/dsrole-runtime-live-oracle/x86_64-pc-windows-gnu-1473414/`.
- x86: `target/dsrole-runtime-live-oracle/i686-pc-windows-gnu-1475763/`.
- Both architectures: builtin and native each passed two 35-row probe
  processes; resources were absent on both. Both kill and wait commands exited
  successfully in all four sessions. Logs retain source hashes, compile/build
  commands, PE dumps, paths, traces, resource observations and cleanup status.
- In these runs the independently queried domain had seven UTF-16 units
  (`MANJARO`); that observed value is not an expectation.
