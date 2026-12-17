# Independent mf3216.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
`live_runtime_oracle.rs` imports neither runtime/model implementation nor its
definitions/builder. It verifies six cached source hashes:
`dlls/mf3216/{Makefile.in,mf3216.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`; Makefile/spec text is exact.
See [PORTING.md](../PORTING.md) for the native contract and build dependencies.

## Running

From `/home/neo/dev/mustum`, use the existing bounded offline runner. It sets
`MPF_CARGO` to direct installed Cargo (not a rustup shim), seeded Cargo state,
HOME/XDG/temp and all generated files under `target/`, with toolchain automatic
installation disabled. Cached pinned sources under `target/wine` are required.

```sh
# Full x64 baseline + paired comparison + host helpers.
python3 -B target/phase5-runner/run.py 900 mf3216-doc-live-x64 \
  MPF_MF3216_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-mf3216-runtime --test live_runtime_oracle -- --include-ignored --test-threads=1
# Full x86 suite, explicitly rebuilding core from installed sources offline.
python3 -B target/phase5-runner/run.py 900 mf3216-doc-live-x86 \
  MPF_MF3216_RUNTIME_LIVE=1 MPF_MF3216_RUNTIME_TARGET=i686-pc-windows-gnu MPF_MF3216_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-mf3216-runtime --test live_runtime_oracle -- --include-ignored --test-threads=1
```

Exactly `MPF_MF3216_RUNTIME_LIVE=1` enables the two ignored live tests.
`MPF_MF3216_RUNTIME_TARGET` defaults to `x86_64-pc-windows-gnu`; the only other
value is `i686-pc-windows-gnu`. Both use private win64/WoW64 prefixes.
The x86 paired build **requires** `MPF_MF3216_RUNTIME_BUILD_STD=1`; leave it
unset for x64. Baseline-only tests do not rebuild the DLL and need no such flag.
The core rebuild requires installed Rust core/vendor sources, not downloads.

`builtin_baseline` independently exercises the installed module and controls.
`native_mf3216_matches_wine` runs that baseline first, safely archives previous
output, builds a fresh unmarked native DLL offline through `xtask mf3216-dll`,
then compares both lanes' complete repeated stdout **and normalized stderr**.
`data/archive.rs` checks canonical paths, symlinks/nonregular outputs and all
archive collisions before moving an old DLL to `pre-build-mf3216.dll`.
Seven archival tests keep even socket/escape fixtures under the real `target/`.

## Confinement and tools

Shared `mpf-vga-runtime/tests/data/sandbox.rs` confines version/init/compile/
probe/cleanup commands: read-only host/source except `target/`, private network
and cleared environment, target-backed `/tmp` and `/dev/shm`, masked `/run`,
minimal devices, null stdin and bounded timeouts. Every session attempts
wineserver **kill AND wait**, including before overlay changes and on failure;
wait is attempted even if kill fails. No background jobs or host installations.
The candidate build alone allows nested user namespaces and fresh `/proc`;
an enclosing sandbox must permit those. Trusted tools/no concurrent hostile
repository mutation are assumed.

Requires Wine 11.22, wineserver, Clang, matching MinGW GCC/objdump and bwrap.
The independent C probe does not import mf3216.dll. x64 uses Clang's Windows
GNU target. x86 preprocesses with GNU headers, compiles with the MSVC target
(same Win32 C/stdcall ABI), removes only optional `.sxdata`, then MinGW-links
an `_except_handler3` import from `msvcrt.dll`. No SEH registration, scope table
or unwind code is patched. `dlltool --temp-prefix` is absolute and in-target,
keeping temporary files out of the read-only cwd. Those probe dependencies
are not native mf3216 imports. Candidate/probe/init/compile/shutdown bounds
are 600/60/100/30/20 seconds, with three-second kill grace.

## Positive trace contract

Each lane runs two independent probes; each repeats initial load plus two
reloads. All **2918 stdout lines** must equal source-derived expectations:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact resolved path, correct
  machine/PE shape, console 6.0/OS 4.0, executable entry, no resources/TLS/
  bound/delay/CLR startup. Exactly two named/ordinal code exports, no entry
  aliases/forwarders, nine missing names and three missing ordinals.
- Exactly `kernel32.dll!DisableThreadLibraryCalls` and `RaiseException`,
  actually resolved. Loader entry equals PE entry; `IMAGE_IS_DLL`,
  `PROCESS_ATTACHED` and `NO_DLL_CALLS` are checked **before manual hooks**.
  Real repeat-load/refcount, joined-thread and final-unload checks preserve
  ordinary DLL behavior, not wmilib's driver state.
- A reversible DisableThreadLibraryCalls IAT hook observes **960 entry cases
  per load, 2880 per probe**: six instances, five reserved pointers, eight
  reasons and four backend BOOL values. Only reason exactly 1 calls once with
  the unchanged full-width instance; entry always returns exactly 1, ignores
  backend result/reserved, preserves stack/buffers/guards, and leaves seeded
  last error unchanged on nonattach or the backend-set error on attach.
- **12 stub catches + one positive local SEH control**, with exact code
  `80000100`, noncontinuable flag 1, two persistent NUL-terminated strings
  `mf3216.dll` / export name. Real nested `__try`/`__finally`/`__except` checks
  abnormal finally, both frame guards, restored stack, continuation, pointer
  persistence after clobbering and continued DLL/OS usability. No VEH,
  longjmp, exception continuation or ExitProcess success adapter is used.
- Initial load calls both exports by name/ordinal, direct and with **four
  retry cases**: RaiseException IAT hook returns twice, verifies stable array/
  string pointers, then really raises on call 3. Reloads repeat names then
  ordinals; all hooks are restored. Completion reports six loads/unloads.

Successful stderr is retained in full, including the verified path:

| Architecture | Total lines | Dispatcher diagnostics / PC format per exception |
| --- | --- | --- |
| x64 | 14 | 13; one 16-hex-digit PC |
| x86 WoW64 | 27 | 26; 16-hex-digit transition then 8-hex-digit dispatch |

The first raw line must be exactly the requested module path. Only after
verification is it replaced by `loaded module: <MODULE>`. Both WoW64 lines
are checked and retained, never deduplicated. Nonzero PC, widths/address-space
bounds, consistent numeric caller and exact `(kernelbase.dll+OFFSET)` are
checked; only the absolute ASLR PC becomes `<PC>`. Message text
`unimplemented function mf3216.dll.NAME, aborting`, names/order/count and
relative offsets remain in repeated/paired equality. CRLF becomes LF;
unrelated diagnostics are rejected. Stdout has no address/layout masking.

## Live controls and artifacts

Both lanes require exit **91** for altered entry code (BOOL 2, no disable call;
load succeeds but loader NO_DLL_CALLS proof fails), changed first export name,
changed `.rdata` exception-module string, and a missing explicit native path.
The missing-path control requires empty stdout and exactly one load-failure
stderr line: there is **no builtin fallback** under `mf3216=n`.

Builtin mutations bind altered marked copies **read-only over the actual
installed** `/usr/lib/wine/{x86_64,i386}-windows/mf3216.dll`, only after server
kill AND wait. Merely loading a marked copy with `=b` can redirect to the real
installed bytes; path reporting alone is insufficient. Host files are never
rewritten. After removing overlays, an unmarked unchanged builtin must also
reproduce the full positive stdout/stderr under `=n`. Candidate mutations use
its own bytes/parsed RVAs, not installed PE layout assumptions.

Raw/normalized traces, expectations, commands, statuses, source hashes/pin,
reference/fresh DLLs, mutations, summaries and repeated cleanup logs stay in
`target/mf3216-runtime-live-oracle/`.

## Recorded evidence and separate fixture gap

Both inspected integrated logs report **11 passed** (baseline, paired, nine
helpers), superseding earlier attempts before builder integration:

- `target/phase5-runner/mf3216-live-x64-integrated.log`
- `target/phase5-runner/mf3216-live-x86-integrated.log`

Live suites were not rerun for this documentation update. The initial
`cargo test --locked --offline -p xtask -p mpf-mf3216-runtime -p mpf-mf3216`
failed the **existing portable** `live_wine_exports_and_stub_behavior_match_the_model`
integration test: its separate
`target/oracle/wine-build/dlls/mf3216/x86_64-windows/mf3216.dll` fixture is
missing (`mf3216-host-integrated.log`). That fixture gap is distinct from the
new installed-Wine/fresh-native proof. The test remains unchanged and enabled.
A fresh explicitly filtered host run passes
(`target/phase5-runner/mf3216-doc-focused-host.log`):

```sh
python3 -B target/phase5-runner/run.py 180 mf3216-doc-focused-host -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p xtask -p mpf-mf3216-runtime -p mpf-mf3216 -- \
  --skip live_wine_exports_and_stub_behavior_match_the_model
```

This filter is visible, not a silent fixture skip; without `--include-ignored`
the new live tests remain ignored in host runs. Host checks alone do not prove
Windows assembly. Workspace fmt has pre-existing unrelated differences;
exact changed Rust-file formatting is a separate check, not a clean workspace
claim. Neither an EMF converter, native Windows execution, global coverage
completion nor completed Phase 5 is claimed.
