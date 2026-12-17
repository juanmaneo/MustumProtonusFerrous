# Independent wlanui.dll Wine/native oracle

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
The [harness](live_runtime_oracle.rs) imports neither runtime/model nor
builder/definitions for expectations. It checks ten cached source hashes:
`dlls/wlanui/{Makefile.in,wlanui.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}`, `server/mapping.c`.
Makefile/spec text is exact, including `-Wb,--prefer-native`. See the
[native contract/build](../PORTING.md) for six code exports, default BOOL
entry and the fully validated build-time `DllCharacteristics` 0x10 update.
No working Wi-Fi UI/COM server, resources or module logger are expected.

## Running

From `/home/neo/dev/mustum`, use the existing bounded offline runner. It sets
`MPF_CARGO` to direct installed Cargo, supplies seeded offline state and
HOME/XDG/temp/artifacts under `target/`, and disables automatic installation.
Cached sources, installed Wine 11.22 and the tools below are required.

```sh
# Full x64 API/policy baseline + paired comparison + helpers.
python3 -B target/phase5-runner/run.py 900 wlanui-doc-live-x64 \
  MPF_WLANUI_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-wlanui-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
# Full x86 suite, rebuilding core offline from installed sources.
python3 -B target/phase5-runner/run.py 900 wlanui-doc-live-x86 \
  MPF_WLANUI_RUNTIME_LIVE=1 MPF_WLANUI_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_WLANUI_RUNTIME_BUILD_STD=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-wlanui-runtime --test live_runtime_oracle \
  -- --include-ignored --test-threads=1
```

Exactly `MPF_WLANUI_RUNTIME_LIVE=1` enables the two ignored live tests.
The target defaults to `x86_64-pc-windows-gnu`; only `i686-pc-windows-gnu` is
also accepted. Both use private win64/WoW64 prefixes. x86 paired builds require
`MPF_WLANUI_RUNTIME_BUILD_STD=1` and installed Rust core/vendor sources, not
downloads; leave BUILD_STD unset for x64. Baseline-only selection
`builtin_baseline -- --ignored` needs no BUILD_STD flag.

`native_wlanui_matches_wine` runs the full installed API/policy baseline,
archives old output safely, builds fresh unmarked bytes through integrated
`xtask wlanui-dll`, compares complete repeated API stdout/normalized stderr,
and runs a separate complete policy matrix with the fresh candidate.
There is no fake builder/fallback adapter. Seven archival tests check
canonical paths, symlinks/nonregular outputs, work escapes and every collision
before moving output to `pre-build-wlanui.dll`; fixtures stay under `target/`.

## Forced API parity

Each API lane runs two probes, each with initial load and two reloads.
Every one of **2946 stdout lines** must match source-derived expectations:

- Ordinary `LoadLibraryA`, never DONT_RESOLVE; exact path, machine/PE shape,
  console 6.0/OS 4.0, executable nonexported entry, prefer bit set, no resources/
  TLS/bound/delay/CLR startup. Six named/ordinal code exports, no forwarders or
  aliases; nine missing names and three missing ordinals. Only kernel32
  `DisableThreadLibraryCalls`/`RaiseException` imports, resolved normally.
- Real loader entry/`IMAGE_IS_DLL`/`PROCESS_ATTACHED`/`NO_DLL_CALLS` before hooks,
  repeat-load/refcount, joined-thread, unload and registration-removal checks.
- **960 entry cases/load, 2880/probe**: six instances × five reserved pointers ×
  eight reasons × four backend BOOLs. Exact attach-only dispatch with unchanged
  instance, BOOL 1 despite backend failure, ignored reserved, stack/buffer/frame
  guards, seeded nonattach or backend-set attach last error. IAT hooks restore.
- **36 stub catches + one positive local SEH control**: exact exception
  `80000100`, noncontinuable flag 1, two persistent NUL-terminated strings
  `wlanui.dll` / export name. Nested `__try`/`__finally`/`__except` verifies
  abnormal finally, guards, SP restoration, continuation, persistence after
  clobbering and DLL/OS usability. No VEH, longjmp, exception continuation or
  ExitProcess success adapter.
- **12 retry cases**: RaiseException hook returns twice with identical
  argument-array/string pointers, then really raises on call 3. Every export
  runs by name/ordinal, six calls each across reloads; six loads/unloads complete.

| API stderr | Total lines | Dispatcher PC format per exception |
| --- | --- | --- |
| x64 | 38: exact path + 37 diagnostics | One 16-hex-digit PC |
| x86 WoW64 | 75: exact path + 74 diagnostics | 16-hex then 8-hex PC |

The raw path is verified before becoming `loaded module: <MODULE>`. Every
line is retained/validated for names/order/count, nonzero PC, width/address-space
bounds, consistent caller and `(kernelbase.dll+OFFSET)`. Only absolute ASLR
PCs become `<PC>`; offsets and full `unimplemented function wlanui.dll.NAME,
aborting` messages remain in repeated/paired equality. Both WoW64 lines stay,
never deduplicated. CRLF becomes LF; extra/missing/unrelated stderr fails.
Stdout is not masked.

Entry (BOOL 2/no thread-disable), export-name and exception-module mutations
must reject with **91**. Missing explicit native path requires **91**, empty
stdout and exactly one load-failure stderr line: no fallback under `wlanui=n`.
Builtin mutations bind altered copies **read-only over the actual installed**
`/usr/lib/wine/{x86_64,i386}-windows/wlanui.dll` after kill AND wait; marked-copy
loading/path reporting alone can redirect to original bytes. An unmarked
unchanged reference must reproduce the whole trace under native-only loading.
Candidate mutations use its own parsed RVAs; host DLLs are never rewritten.

## Real loader policy

[policy.rs](data/policy.rs) runs **24 real competition cases per lane and
architecture**: builtin bit set/clear × native candidate bit set/clear × six
orders, in fresh processes with both competitors present:

| Order | Builtin bit set | Builtin bit clear |
| --- | --- | --- |
| default (`LO_DEFAULT`) | native | builtin |
| `n`, `n,b` | native | native |
| `b`, `b,n` | builtin | builtin |
| disabled | no load, error 126 | no load, error 126 |

**The source policy acts on the builtin's bit, not the candidate's.** Toggling
the candidate bit leaves every winner unchanged: a live negative control,
not proof that setting it on a native file forces native selection. Both
source-defined positive images still require 0x10 for header fidelity.

The unmarked candidate occupies the fresh prefix's actual
`drive_c/windows/system32/wlanui.dll` (x64) or `syswow64/wlanui.dll` (x86).
C derives/verifies that directory with GetSystemDirectoryA/GetSystemWow64DirectoryA
and ordinarily loads its absolute Windows path. This reaches
`get_load_order(..., is_system_dir=TRUE, ...)`, bypassing the app-local
no-version heuristic; an arbitrary app-directory DLL would not prove default.
`WINEDLLPATH` must be absent. Default **removes** `WINEDLLOVERRIDES`, not an
empty variable or `wlanui=default`; disabled uses **`wlanui=`**, never
`wlanui=disabled`. Explicit orders use their exact module override. After
prefix initialization and kill/wait, all three registry files are audited
for applicable `wlanui`/`*wlanui` overrides; no registry override is written.

The marked competitor is a target-local controlled copy bound read-only over
the actual installed Wine file. Prefix installation checks canonical ancestors
and unlinks old leaf symlinks/hardlinks without following/truncating targets.
Every case/change is separated by wineserver **kill AND wait**.

Both competitors report the same Windows path, so pathname is insufficient.
Winner proof requires the **mapped builtin marker AND actual mapped 64-byte
DOS-header FNV-1a64 fingerprint**, plus observed prefer bit, exports/imports,
real loader flags and unload/registration removal. Distinct 16-byte tags in
unused DOS `e_res2` fields identify the competitors without changing code,
marker, e_lfanew or DllCharacteristics. Expected hashes come independently
from the controlled files and remain raw, never normalized. Each lane's full
matrix is checked against its own hashes and the same selection rule, not
falsely equated to another image's fingerprint. Baseline uses an unmarked
installed reference; the paired native lane uses freshly built bytes.
Each case has one stdout row; loaded stderr is exactly the checked system
path, disabled stderr empty. Full 24-row expected/observed traces are retained.

## Confinement and tools

Shared `mpf-vga-runtime/tests/data/sandbox.rs` confines version/init/compile/
probe/cleanup: read-only host/source except `target/`, private network,
cleared environment, target-backed `/tmp` and `/dev/shm`, masked `/run`,
minimal devices, null stdin and bounded timeouts. Sessions attempt wineserver
kill AND wait even on failure; wait is attempted even if kill fails. Candidate
builds alone allow nested user namespaces/fresh `/proc`; an outer sandbox must
permit them. Trusted tools/no hostile concurrent mutation are assumed.

Requires Wine/wineserver, Clang, matching MinGW GCC/objdump, bwrap and timeout.
x64 compiles with Clang's Windows GNU target. For the installed i686 GNU
SEH-label issue, x86 preprocesses with GNU headers, compiles with the MSVC
target (same Win32 ABI), removes only optional `.sxdata`, then MinGW-links
`_except_handler3` from msvcrt. No SEH registration/scope table/unwind code is
patched. Absolute target-local `dlltool --temp-prefix` keeps temp files out
of the read-only cwd. Probe imports allow only explicit OS/CRT dependencies,
not wlanui/backends; probe CRT imports are not candidate dependencies.
Candidate/probe/init/compile/shutdown bounds are 600/60/100/30/20 seconds,
with three-second kill grace. Four policy helper tests also cover bit/hash
independence, source-derived orders and prefix filesystem safety.

## Recorded evidence and limits

Both inspected full integrated logs report **17 passed**: baseline, paired,
seven archival, four API/import/stderr and four policy helpers:

- `target/phase5-runner/wlanui-live-x64-integrated.log`
- `target/phase5-runner/wlanui-live-x86-integrated.log`

These supersede obsolete pre-integration status: fresh-native pairing now
passes both architectures. Retained paired traces confirm `2x2946` stdout,
`2x38` / `2x75` stderr per API lane and all 24 cases in each policy lane.
Live suites were not rerun for this doc edit. Sources/pin, PE audits, DLLs,
raw/normalized API traces, competitors/fingerprints, policy matrices, registry
audits, commands/statuses and cleanup stay in `target/wlanui-runtime-live-oracle/`.

Other inspected logs under `target/phase5-runner/`: `wlanui-model-host.log`
(model `--lib`: 2 passed), `wlanui-host-integrated.log` (runtime: 3 unit +
15 helpers passed, 2 live ignored; xtask: 238 unit + 4 CLI passed, 1 filtered)
and `wlanui-final-clippy.log` (scoped strict Clippy completed).

The **separate legacy portable** `live_wine_matches_every_named_stub_export`
remains untouched and unrun. It requires absent `wine-build/wine`,
`probes/stubprobe.exe`, `prefix` and the matching DLL under `wine-build/dlls`
in `target/oracle`; missing prerequisites are not an observed test failure.
Model-only reproduction uses `cargo test --locked --offline -p mpf-wlanui
--lib` inside the same runner. Scoped formatting is not a clean-workspace
claim. **Phase 5 remains incomplete**: this is pinned stub/entry/image and
Wine-policy compatibility, not WLAN/COM functionality, native Windows
execution or global coverage completion.
