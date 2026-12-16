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
builder at `target/version-runtime-live-runner/cargo-home`. For i686, use an
installed toolchain with rust-src and `--build-std` if an installed i686 standard
library is unavailable. The builder scopes `RUSTC_BOOTSTRAP=1` to that build;
both the installed stable and nightly lanes work offline. Overrides `MPF_WINE`, `MPF_WINESERVER`, `MPF_WINEBUILD`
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
are examples for this host). Keep all temporary state under `target/`. The
standalone host harness remains available:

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

The tracked Cargo integration target also runs the host tests and both live
suites. Use the installed Cargo binary, a target-backed HOME/TMPDIR/CARGO_HOME,
and the matching toolchain on PATH. For
example, with that environment configured:

```sh
cargo test --locked --offline -p mpf-gameinput-runtime --test live_runtime_oracle -- --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-gameinput-runtime --test live_runtime_oracle -- --ignored --exact native_ginput_logging_matches_wine --nocapture
MPF_GAMEINPUT_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-gameinput-runtime --test live_runtime_oracle -- --ignored --exact native_gameinput_matches_wine_builtin --nocapture
```

Repeat both live commands with `MPF_GAMEINPUT_RUNTIME_TARGET=i686-pc-windows-gnu`,
`MPF_GAMEINPUT_RUNTIME_BUILD_STD=1`, and `MPF_CARGO` pointing to the installed
Cargo used for the native build. The recorded i686 run used nightly; stable
with installed rust-src also works. The host test binary stays Linux-native; the probes and DLLs are
built for the selected Windows architecture. Live failures are failures, not
skips; each session attempts kill and wait even if verification fails.

Use the two printed main-oracle artifact directories to compare architectures explicitly:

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

The main oracle additionally checks four cold-channel cases with
`WINEDEBUG=-all`, including the precise inaccessible-GUID read fault at
`0x1234500f`. Historical candidates returned normally; the oracle requires
Wine's exception on both sides.

### Strict logging oracle

`native_ginput_logging_matches_wine` builds the tracked `data/logging-probe.c`
and runs a new process for every combination of three `WINEDEBUG` settings and
sixteen scenarios, for **48 cases per DLL per architecture**. `logging.rs`
contains an independent expected matrix, not expectations copied from the live
builtin or candidate output:

| Scenario | `-all` | `-all,fixme+ginput` | `-all,+ginput,fixme-ginput` |
| --- | --- | --- | --- |
| control | X R R R R | X R R R R | X R R R R |
| valid | R R R R | R R R R | R R R R |
| clsid | C C R R | C C R C | C C R C |
| riid | I I R R | I I R I | I I R I |
| both | I I R R | I I R I | I I R I |
| warm-clsid | G R R R R | G C C R C | G C C R C |
| warm-riid | G R R R R | G I I R I | G I I R I |
| warm-both | G R R R R | G I I R I | G I I R I |
| null-clsid / null-riid / null-both | R R R R | R R R R | R R R R |
| low-clsid / low-riid / low-both | R R R R | R R R R | R R R R |
| null-low / low-null | R R R R | R R R R | R R R R |

R returns `CLASS_E_CLASSNOTAVAILABLE`; G is the warm-up `GameInputCreate`
returning `E_NOTIMPL`. X is the caller's control read fault at `0x12345000`;
C/I are GUID read faults at `0x1234500f`/`0x2345600f`. All exceptions must have
code `c0000005`, flags 0, two parameters, and operation 0. Each row requires the
exact case, step, call kind, HRESULT or exception, last-error `12345678`, all
three unchanged output guards, and restored stack pointer. Exception rows are
printed only after caller SEH transfers to `__except`; the end markers and
subsequent calls also require actual unwind and continuation. The x86 control
read is deliberately out-of-line so Clang emits an unwindable call site.

Only the FIXME-enabled setting emits debug lines: exactly one precisely
formatted message for every R/G step (49 total per DLL). The other settings
require exact absence, including no other channel or trace output. The whole
stdout/stderr streams are compared byte-for-byte, including probe CRLF versus
Wine logger LF, line order, GUIDs, output pointer width/value, and final
newlines. Only valid, consistent raw thread IDs and the independently verified
exact per-lane DLL-path line are normalized. Both lanes are checked against the
matrix and compared to each other, including when independent assertions fail.
Expected streams, normalized streams, verification reports, raw streams, exit
statuses and comparison reports are retained. No output lines are filtered.

The x86 SEH import library uses a target-local `dlltool --temp-prefix`; both
that fix and the out-of-line control helper are in the tracked harness, not
only the old `target/gameinput-debug-harness` copy. Host negative tests remove,
mutate and duplicate every line, mutate every normalized byte, and test extra
lines, malformed/pre-normalized thread IDs, inconsistent threads, wrong paths,
channels, casing, line endings, and incomplete/reordered comparisons.

These tests do not prove behavior on other architectures, Windows, real game
input devices, or untested loader states.

## Recorded tracked Cargo run (2026-12-16)

All Cargo test invocations ran under mandatory bubblewrap, with read-only host
and repository except `target/`, target-backed home/tmp/shm, cleared environment
and private networking. Native builds, probes and cleanup used the harness's
additional bounded bubblewrap commands. The outer sandbox mounted a fresh
`/proc` so nested bubblewrap could set up its UID map; it did not allow host
filesystem writes.

- Host: **7 passed, 4 opt-in tests ignored**, including the actual isolation
  check and strict logging/negative tests.
- Logging x64: `target/gameinput-runtime-live-oracle/logging-x86_64-pc-windows-gnu-1720944/`.
- Logging i686: `target/gameinput-runtime-live-oracle/logging-i686-pc-windows-gnu-1721796/`.
- Both logging tests passed: **192 independently verified cases, 816 steps
  (180 caught/unwound exceptions, 636 returns), 196 exact debug messages** across
  the four DLL/architecture lanes. The 128 non-FIXME processes emitted no debug
  messages. Each architecture compared 48 complete stream
  pairs between builtin and native. Null and low-pointer literals each occur
  72 times in the checked diagnostic streams.
- Main x64: `target/gameinput-runtime-live-oracle/x86_64-pc-windows-gnu-1722878/`.
- Main i686: `target/gameinput-runtime-live-oracle/i686-pc-windows-gnu-1723587/`.
- Both main tests passed: **42 baseline + 32 entry + 4 cold rows per DLL**,
  **312 total rows** across the four lanes. The tracked `compare_architectures`
  Cargo test also passed, rechecking all four traces and comparing 41 portable
  baseline + 32 entry + 4 cold rows (77 portable rows per trace).
- All eight sessions' **16 kill/wait commands exited 0**. Commands, Cargo output
  and statuses for this resumed verification are under
  `target/gameinput-final-20261216/`; `evidence.json` records the audited counts. Native source/builder hashes stayed unchanged during these
  runs, and logging/main used identical native DLL snapshots per architecture.
- No native mismatches remain in these tested cases. These runs followed the
  final assembly resolver/backend, RIID-before-CLSID duplication, null/low GUID,
  and formatter foreign-call fixes. Disassembly confirms zero calls inside all
  three Rust formatters on both architectures. There are no CRT imports.
- This does not test injected debug-helper exceptions, scratch-ring aliasing,
  output-buffer overflow or concurrent initialization. Wine's native-Windows
  fallback remains unimplemented; the DLL stays **partial**.
