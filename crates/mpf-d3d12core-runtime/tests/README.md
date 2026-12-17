# Independent d3d12core.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
The [harness](live_runtime_oracle.rs) imports neither runtime/model code nor
builder/definitions. It checks six cached source SHA256s under `target/wine`:
`dlls/d3d12core/{Makefile.in,d3d12core.spec}`,
`libs/winecrt0/{dll_main.c,stub.c}`, `tools/winebuild/import.c` and
`dlls/ntdll/loader.c`, plus exact Makefile/spec text. See the
[native contract and build](../PORTING.md).

**Both exports are unknown-signature executable stubs:** ordinal 1
`D3D12GetInterface`, ordinal 2 `D3D12SDKVersion`. At this pin SDKVersion is
**not data**. Both are actually called by name and ordinal with real caller
SEH; no Direct3D/VKD3D implementation is needed.

## Running

From `/home/neo/dev/mustum`, use the existing bounded offline runner. It sets
`MPF_CARGO` to direct installed Cargo, uses seeded offline Cargo state,
disables automatic toolchain installation and confines HOME/XDG/temp/artifacts
to `target/`. Cached pinned sources and installed Wine 11.22 are required.

```sh
# Full x64 baseline + paired comparison + helpers.
python3 -B target/phase5-runner/run.py 900 d3d12core-doc-live-x64 \
  MPF_D3D12CORE_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-d3d12core-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
# Full x86 suite, rebuilding core offline from installed sources.
python3 -B target/phase5-runner/run.py 900 d3d12core-doc-live-x86 \
  MPF_D3D12CORE_RUNTIME_LIVE=1 MPF_D3D12CORE_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_D3D12CORE_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-d3d12core-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
```

Exactly `MPF_D3D12CORE_RUNTIME_LIVE=1` enables the two ignored live tests.
The target defaults to `x86_64-pc-windows-gnu`; only `i686-pc-windows-gnu` is
also accepted. Both use private win64/WoW64 prefixes. The x86 paired build
requires `MPF_D3D12CORE_RUNTIME_BUILD_STD=1` and installed Rust core/vendor
sources, not downloads; leave BUILD_STD unset for x64. Baseline-only tests
need no BUILD_STD flag; select `builtin_baseline -- --ignored`.

`native_d3d12core_matches_wine` runs the full installed baseline first,
archives any old output, builds a fresh unmarked DLL through the integrated
`xtask d3d12core-dll`, then compares both lanes' complete repeated stdout
**and normalized stderr**. Seven archival tests check canonical paths,
symlinks/nonregular outputs, work escapes and every archive collision before
moving the old DLL to `pre-build-d3d12core.dll`. Even socket/escape fixtures
stay under the real `target/`.

## Confinement and tools

Shared `mpf-vga-runtime/tests/data/sandbox.rs` confines version/init/compile/
probe/cleanup commands: read-only host/source except `target/`, private
network, cleared environment, target-backed `/tmp` and `/dev/shm`, masked
`/run`, minimal devices, null stdin and bounded timeouts. Sessions attempt
wineserver **kill AND wait**, including on failure and before overlay changes;
wait is attempted even if kill fails. No host installation or rewriting.
Candidate builds alone permit nested user namespaces and fresh `/proc`, so
an outer sandbox must allow them. Trusted tools/no hostile concurrent
repository mutation are assumed.

Requires Wine/wineserver 11.22, Clang, matching MinGW GCC/objdump, bwrap and
timeout; x86 also uses objcopy/dlltool. x64 compiles directly with Clang's
Windows GNU target. For the installed i686 GNU SEH-label issue, x86
preprocesses with GNU headers, compiles with the MSVC target (same Win32
C/stdcall ABI), removes only optional `.sxdata`, then MinGW-links an
`_except_handler3` import from `msvcrt.dll`. No SEH registration, scope table
or unwind code is patched. Absolute target-local `dlltool --temp-prefix`
keeps its temporary files out of the read-only cwd.

The linked **probe** import audit permits only kernel32 and explicit OS CRT
imports; it rejects duplicates, d3d12core, d3d12, VKD3D, Vulkan and every other
backend. The **tested DLL** separately imports exactly kernel32
`DisableThreadLibraryCalls` and `RaiseException`, both actually resolved.
Probe CRT dependencies are not native module dependencies. Candidate/probe/
init/compile/shutdown bounds are 600/60/100/30/20 seconds, with three-second
kill grace.

## Positive trace and controls

Each lane runs two probes; each performs initial load plus two reloads.
Every one of the **2918 stdout lines** must match source-derived expectations:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact path, machine/PE shape,
  console 6.0/OS 4.0, executable nonexported entry, no resources/TLS/bound/
  delay/CLR startup. Exactly two named/ordinal code exports, no forwarders or
  aliases, nine missing names and three missing ordinals.
- Before manual hooks, loader entry equals PE entry with `IMAGE_IS_DLL`,
  `PROCESS_ATTACHED` and `NO_DLL_CALLS`. Real repeat-load/refcount, joined-thread,
  unload and registration-removal checks preserve ordinary DLL behavior.
- **960 guarded entry cases/load, 2880/probe**: six instances, five reserved
  pointers, eight reasons, four backend BOOLs. Only reason exactly 1 calls
  once with the unchanged full-width instance. Entry always returns BOOL 1,
  ignores backend result/reserved, preserves stack/buffers/guards and retains
  seeded last error on nonattach or the backend-set error on attach.
- **12 stub catches plus one positive local SEH control**: exact code
  `80000100`, noncontinuable flag 1, two persistent NUL-terminated strings
  `d3d12core.dll` / export name. Nested `__try`/`__finally`/`__except` verifies
  abnormal finally, frame guards, restored stack, continuation, persistence
  after clobbering and DLL/OS usability. No VEH, longjmp, exception continuation
  or ExitProcess success adapter.
- **Four retry cases**: RaiseException IAT hook returns twice, verifies stable
  argument-array/string pointers, then really raises on call 3. Both exports
  receive six actual calls each across name/ordinal/reload modes; SDKVersion
  is never read as a variable. Hooks restore; six loads/unloads complete.

| Successful stderr | Total lines | Dispatcher PC format per exception |
| --- | --- | --- |
| x64 | 14: verified path + 13 diagnostics | One 16-hex-digit PC |
| x86 WoW64 | 27: verified path + 26 diagnostics | 16-hex then 8-hex PC |

The first raw line must exactly equal the requested module path before it
becomes `loaded module: <MODULE>`. Every dispatcher line is retained and
validated for exact name/order/count, nonzero PC, width/address-space bounds,
consistent numeric caller and `(kernelbase.dll+OFFSET)`. Only the absolute
ASLR PC becomes `<PC>`; caller offsets and the full message
`unimplemented function d3d12core.dll.NAME, aborting` remain in repeated/paired
equality. Both WoW64 lines are kept, never deduplicated. CRLF becomes LF;
extra/missing/unrelated diagnostics are rejected. Stdout has no masking.

Both lanes require exit **91** for altered entry code (BOOL 2/no thread-disable
call), first export name, exception-module string and missing explicit native
path. The missing-path control additionally requires empty stdout and exactly
one load-failure stderr line: **no builtin fallback** under `d3d12core=n`.
Marked builtin mutations are bound **read-only over the actual installed**
`/usr/lib/wine/{x86_64,i386}-windows/d3d12core.dll` after server kill AND wait;
loading marked copies alone can redirect to the original installed bytes.
After overlays are removed, an unmarked unchanged reference must reproduce
the full positive trace under native-only loading. Candidate mutations use
its own parsed RVAs. Commands, hashes/pin, PE audits, DLLs, raw/normalized
traces, summaries and cleanup logs stay in `target/d3d12core-runtime-live-oracle/`.

## Recorded evidence and limits

Both inspected full integrated logs report **13 passed**: baseline, paired,
seven archival helpers and four trace/SDKVersion-code/import-audit/stderr helpers:

- `target/phase5-runner/d3d12core-live-x64-integrated.log`
- `target/phase5-runner/d3d12core-live-x86-integrated.log`

These supersede the earlier pre-integration paired attempts; fresh-native
pairing is now verified on both architectures. Retained paired summaries
confirm `2x2918` stdout and `2x14` / `2x27` normalized stderr lines per lane,
with all controls and kill AND wait. Live suites were not rerun for this doc edit.

Other inspected logs under `target/phase5-runner/`:
`d3d12core-host-integrated.log` (runtime: 3 unit + 11 helpers passed, 2 live
ignored; xtask: 209 unit + 4 CLI passed, 1 filtered) and
`d3d12core-final-watch.log` (that separately selected watch test passed).
Fresh documentation checks also passed: `d3d12core-doc-model-runtime.log`
(model/runtime `--lib`: 8 + 3 passed), `d3d12core-doc-clippy.log`
(scoped `--all-targets -- -D warnings`) and `d3d12core-doc-format.log`
(changed Rust file only).

The **separate legacy portable** `live_wine_matches_every_named_stub_export`
was left unchanged and unrun. It requires absent `target/oracle/wine-build/wine`,
`probes/stubprobe.exe`, `wine-build/dlls/d3d12core/x86_64-windows/d3d12core.dll`
and `prefix` under `target/oracle`; this is a prerequisite gap, not an observed
failure. Model-only host reproduction uses `cargo test --locked --offline
-p mpf-d3d12core --lib` inside the same runner. Scoped Rust formatting is not
a workspace-wide clean claim. No native Windows/Direct3D functionality,
global coverage completion or completed Phase 5 is claimed.
