# Independent ksuser.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Neither the [Rust harness](live_runtime_oracle.rs) nor its C probe imports
runtime/model code, definitions or builder as an expectation. See the
[native contract and offline build](../PORTING.md). All four exports are
unknown-signature raising code, not working KS/device/allocator/clock/pin APIs;
the default winecrt0 entry disables thread calls on exact process attach and
always returns BOOL 1. There is no module logger or discarded stderr.

## Sources and full resource expectation

Setup checks eleven cached SHA256s under `target/wine`:
`dlls/ksuser/{Makefile.in,ksuser.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`include/{common.ver,ntverp.h.in,verrsrc.h}`, `tools/makedep.c` and
`tools/wrc/genres.c`; Makefile/spec text must also match exactly.

The Makefile's `VER_PRODUCTVERSION = 5,3,0,900`, module-derived names,
common.ver defaults and WRC alignment independently construct the entire
**864-byte `RT_VERSION`/1/0** in [data/resources.rs](data/resources.rs).
All fixed fields, eight strings, translation `0409/04b0`, lengths and padding
are checked: file/product version **5.3.0.900**, `Wine ksuser`, `Wine 11.22`,
and the complete 1993–2026 copyright notice. A raw-file walker independently
requires exactly one integer leaf, size 864/codepage 0/reserved 0, and compares
every byte in reference and candidate. No recorded live-output blob or
version/build normalization is used. The builder's three windres container
`wType` conversions are build-only; final payloads are never masked.

## Running

From `/home/neo/dev/mustum`, use the existing bounded offline runner. It sets
`MPF_CARGO` to direct installed Cargo, supplies seeded offline state,
HOME/XDG/temp/artifacts under `target/`, and disables automatic installation.
Cached pinned sources, installed Wine 11.22 and the build tools below are required.

```sh
# Full x64 baseline + paired comparison + helpers.
python3 -B target/phase5-runner/run.py 900 ksuser-doc-live-x64 \
  MPF_KSUSER_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-ksuser-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
# Full x86 suite, rebuilding core offline from installed sources.
python3 -B target/phase5-runner/run.py 900 ksuser-doc-live-x86 \
  MPF_KSUSER_RUNTIME_LIVE=1 MPF_KSUSER_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_KSUSER_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-ksuser-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
```

Exactly `MPF_KSUSER_RUNTIME_LIVE=1` enables the two ignored live tests.
The target defaults to `x86_64-pc-windows-gnu`; the only alternative is
`i686-pc-windows-gnu`. Both use private win64/WoW64 prefixes. x86 paired builds
require `MPF_KSUSER_RUNTIME_BUILD_STD=1` and installed Rust core/vendor sources,
not downloads; leave BUILD_STD unset for x64. Baseline-only selection
`builtin_baseline -- --ignored` needs no BUILD_STD flag.

`native_ksuser_matches_wine` runs the whole installed baseline, archives old
output safely, then builds fresh unmarked bytes through integrated
`xtask ksuser-dll`. It compares both lanes' complete repeated main/resource
stdout and checked normalized stderr, without a fallback/fake builder adapter.
Seven archival tests check canonical paths, symlink/nonregular outputs, work
escapes and every collision before moving output to `pre-build-ksuser.dll`;
even socket/escape fixtures remain under the real `target/`.

## Trace and live controls

Each lane runs two main probes, each with initial load and two reloads.
All **2935 stdout lines** must match source-derived expectations:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact path, machine/PE shape,
  console 6.0/OS 4.0, executable nonexported entry, version resource present,
  no TLS/bound/delay/CLR startup. Four named/ordinal code exports, no forwarders
  or aliases; nine missing names and three missing ordinals. Imports must be
  exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`, resolved.
- Real loader entry/`IMAGE_IS_DLL`/`PROCESS_ATTACHED`/`NO_DLL_CALLS` checked
  before hooks, plus repeated-load/refcount, joined-thread and unload checks.
- **960 entry cases/load, 2880/probe**: six instances × five reserved pointers ×
  eight reasons × four backend BOOLs. Only reason exactly 1 calls once with the
  unchanged full-width instance; entry always returns BOOL 1, ignores backend
  result/reserved, preserves stack/buffers/guards and seeded nonattach or
  backend-set attach last error. All IAT hooks restore.
- **24 stub catches + one positive local SEH control**: exact exception
  `80000100`, noncontinuable flag 1, two persistent NUL-terminated strings
  `ksuser.dll` / export name. Nested `__try`/`__finally`/`__except` verifies
  abnormal finally, guards, SP restoration, normal continuation, persistence
  after clobbering and continued DLL/OS usability. No VEH, longjmp, exception
  continuation or ExitProcess success adapter.
- **Eight retry cases**: RaiseException hook returns twice with stable
  argument-array/string pointers, then really raises on call 3. All exports
  run by name/ordinal, six calls each across reloads; six loads/unloads complete.
  Each normal-load phase also reports all resource bytes.

| Main stderr | Total lines | Dispatcher PC format per exception |
| --- | --- | --- |
| x64 | 26: exact path + 25 diagnostics | One 16-hex-digit PC |
| x86 WoW64 | 51: exact path + 50 diagnostics | 16-hex then 8-hex PC |

The raw path is verified before becoming `loaded module: <MODULE>`. Every
diagnostic is retained and validated for name/order/count, nonzero PC,
width/address-space bounds, consistent numeric caller and
`(kernelbase.dll+OFFSET)`. Only absolute ASLR PCs become `<PC>`; offsets and
full `unimplemented function ksuser.dll.NAME, aborting` messages remain in
repeated/paired equality. Both WoW64 lines stay, never deduplicated. CRLF
becomes LF; extra/missing/unrelated stderr fails. Stdout is not masked.

Two dedicated resource probes per lane each produce **31 stdout lines**:
ordinary/datafile/image-resource loads, first/repeated/retained/reloaded
observations, **12 full 864-byte rows**, nine loads/nine frees. Normal handles
are untagged/registered/attached with thread calls disabled; resource handles
have tags 1/2, no loader registration and independent repeated mappings.
Both A/W enumeration and FindResource/FindResourceEx require exactly 16/1/0;
SizeofResource/LoadResource/LockResource and obsolete FreeResource/continued
lock/size behavior are exercised. Every byte, including padding, is compared.
Resource stderr must be exactly one checked path line and nothing else.

Each lane also checks:

- Entry changed to BOOL 2/no disable call, first export name and exception
  module-string mutations: require rejection **91**.
- One meaningful version-byte mutation, `Wine ksuser` → `Xine ksuser`: require
  a successful full resource lifecycle exposing exactly that change in all
  12 rows, then rejection by the unchanged positive expectation. No masking.
- Wrong resource HMODULE (the probe executable): require inventory failure
  **91**, not accidental observation of the DLL's bytes.
- Missing explicit native path: **91**, empty stdout and exactly one failure
  stderr line, proving **no builtin fallback** under `ksuser=n`.

Builtin mutations bind altered copies **read-only over the actual installed**
`/usr/lib/wine/{x86_64,i386}-windows/ksuser.dll` only after server kill AND wait.
Marked-copy loading/path reporting alone can redirect to the original bytes.
Host files are never rewritten; candidate mutations use its own parsed RVAs.
After overlays are removed, an unmarked unchanged reference must reproduce
full main **and resource** traces under native-only loading.

## Confinement and tools

Shared `mpf-vga-runtime/tests/data/sandbox.rs` confines version/init/compile/
probe/cleanup: read-only host/source except `target/`, private network,
cleared environment, target-backed `/tmp` and `/dev/shm`, masked `/run`,
minimal devices, null stdin and bounded timeouts. Sessions attempt wineserver
**kill AND wait**, including on failure; wait is attempted even if kill fails.
Only builds permit nested user namespaces/fresh `/proc`; an outer sandbox
must allow those. Trusted tools/no hostile concurrent mutation are assumed.

Requires Wine/wineserver, Clang, matching MinGW GCC/objdump, bwrap and timeout,
plus windres for the candidate. x86 GNU-SEH-label workaround: preprocess with
GNU headers, compile with the MSVC target (same Win32 ABI), remove only optional
`.sxdata`, then MinGW-link `_except_handler3` from msvcrt. No SEH registration,
scope table or unwind code is patched. Absolute target-local
`dlltool --temp-prefix` keeps temporary files out of the read-only cwd.
Probe imports allow only explicit OS/CRT dependencies, never ksuser/backends;
probe CRT imports are not candidate dependencies. Candidate/probe/init/compile/
shutdown bounds are 600/60/100/30/20 seconds, with three-second kill grace.

## Recorded evidence and limits

Both inspected full integrated logs report **15 passed**: baseline, paired,
seven archival, four trace/stub/import/stderr and two resource helpers:

- `target/phase5-runner/ksuser-live-x64-integrated.log`
- `target/phase5-runner/ksuser-live-x86-integrated.log`

These supersede the pre-integration status: fresh-native pairing now passes
both architectures. Retained paired traces confirm all counts above in both
lanes. Live suites were not rerun for this doc edit. Sources/pin, expected
version/resources, PE audits, reference/fresh/mutated DLLs, raw/normalized
traces, commands/statuses and cleanup stay in `target/ksuser-runtime-live-oracle/`.

Other inspected logs under `target/phase5-runner/`: `ksuser-host-integrated.log`
(runtime: 3 unit + 13 helpers passed, 2 live ignored; xtask: 223 unit + 4 CLI
passed, 1 filtered) and `ksuser-final-watch.log` (that separately selected watch
test passed). Fresh documentation checks also passed:
`ksuser-doc-model-runtime.log` (model/runtime `--lib`: 8 + 3 passed),
`ksuser-doc-clippy.log` (scoped `--all-targets -- -D warnings`) and
`ksuser-doc-format.log` (changed Rust file only).

The **separate legacy portable** `live_wine_stub_records_match_every_named_export`
was left unchanged and unrun. It needs absent `wine-build/wine`,
`probes/stubprobe.exe`, `wine-build/dlls/ksuser/x86_64-windows/ksuser.dll` and
`prefix` under `target/oracle`; missing prerequisites are not an observed
failure. Model-only reproduction uses `cargo test --locked --offline
-p mpf-ksuser --lib` inside the same runner. Scoped formatting is not a
workspace-wide clean claim. **Phase 5 remains incomplete**: source-defined
stub/entry/resource compatibility is not KS functionality, native Windows
execution or global coverage completion.
