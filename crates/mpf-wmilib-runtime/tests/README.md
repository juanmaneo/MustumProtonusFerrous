# wmilib live oracle

`live_runtime_oracle.rs` has always-running host helper tests and two
ignored, opt-in Wine tests. Use the target-local environment in
[PORTING.md](../PORTING.md#build), then run from the repository root:

```sh
MPF_WMILIB_RUNTIME_LIVE=1 MPF_WMILIB_RUNTIME_TARGET=x86_64-pc-windows-gnu \
  cargo test --locked --offline -p mpf-wmilib-runtime --test live_runtime_oracle -- \
  --include-ignored --test-threads=1

MPF_WMILIB_RUNTIME_LIVE=1 MPF_WMILIB_RUNTIME_TARGET=i686-pc-windows-gnu MPF_WMILIB_RUNTIME_BUILD_STD=1 \
  cargo test --locked --offline -p mpf-wmilib-runtime --test live_runtime_oracle -- \
  --include-ignored --test-threads=1
```

Both architecture suites have passing recorded runs; see
[Recorded evidence](#recorded-evidence). Leave
`MPF_WMILIB_RUNTIME_BUILD_STD` unset for x64. The default target is
`x86_64-pc-windows-gnu`; the only other accepted target is
`i686-pc-windows-gnu`. Exactly `MPF_WMILIB_RUNTIME_LIVE=1` enables live tests.
`MPF_WMILIB_RUNTIME_BUILD_STD=1` requests the offline x86 core rebuild; omit
it only when x86 target `core` is installed.

- `builtin_baseline` independently runs the builtin lane and its controls.
- `native_wmilib_matches_wine` runs a builtin lane, archives any existing
  candidate, builds a fresh image and runs the native lane. It compares the
  complete repeated stdout **and normalized stderr**, not only success codes.
- `source_derived_trace_and_mutation_helpers` checks expected counts for both
  targets, target/path parsing and malformed mutation inputs on the host.
  Additional `helper_tests` cover strict stderr normalization/rejection,
  symlink-safe output archival and precise entry/export/payload mutations.
  Host helpers do not execute either Windows ABI or the assembly exception paths.

`MPF_CARGO` must name a direct installed stable Cargo, not a rustup shim,
for the paired test's fresh build. Compilation/linking tools are currently
fixed paths: `/usr/bin/clang`, matching `/usr/bin/{x86_64,i686}-w64-mingw32-`
`gcc`/`objdump`, and x86 `objcopy`/`dlltool`. Wine and wineserver are
`/usr/bin/wine` and `/usr/bin/wineserver`; Wine must report exactly 11.22.
Both lanes use fresh **win64** prefixes; x86 requires new-WoW64 support,
not `WINEARCH=win32`.

## Independent sources and image checks

The oracle imports neither the portable model nor the native implementation.
Six source hashes pin Wine 11.22 commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583` under `target/wine`:
`dlls/wmilib.sys/{main.c,Makefile.in,wmilib.sys.spec}`,
`libs/winecrt0/stub.c`, `tools/winebuild/import.c` and `dlls/ntdll/loader.c`.
The Makefile and five-line stub spec are also compared exactly.

`data/wmilib-runtime-oracle.c` dynamically loads an absolute module path;
its imports must include kernel32 and must not include wmilib. The baseline
uses the marked installed image at
`/usr/lib/wine/x86_64-windows/wmilib.sys` or
`/usr/lib/wine/i386-windows/wmilib.sys` with `wmilib.sys=b`. The fresh candidate
is snapshotted into the native lane and selected with `wmilib.sys=n`
(**no builtin fallback**). The resolved path is checked separately on stderr.

The probe checks machine/optional-header shape, native subsystem and
architecture-specific versions, PE DLL/executable bits, a nonexported code
entry, five exact nonforwarded name/ordinal exports, nine missing names and
three missing ordinals. It requires only `kernel32.dll!RaiseException` in
the loaded image's import table, with its IAT already resolved. There are no
resources, TLS, bound/delay imports or CLR startup.

Alignment is checked per lane, not hidden by trace normalization: builtin
section alignment 4096 (file alignment 512 or 4096), unmarked native
section/file alignment 512. Although the **PE DLL bit stays set**, Wine's
loader record must have null `EntryPoint`, clear `LDR_IMAGE_IS_DLL` and
clear `LDR_DONT_RESOLVE_REFS`. This proves resolved driver classification
under ordinary `LoadLibraryA`, not a `DONT_RESOLVE_DLL_REFERENCES` workaround.

Wine's `perform_relocations` skips base relocations for sub-page images, so
the x86 candidate must be PIC rather than depend on a PE relocation directory.
Its call/pop anchor resolves relative module/function strings and the
`RaiseException` IAT slot using only volatile scratch registers
(`eax`/`ecx`/`edx`), preserving nonvolatile registers and rereading the IAT
on retries. The builder validates this instruction/table shape and rejects
base relocations touching executable bytes; its 10 host regression tests
include those PIC and executable-relocation cases.

## What each repeated trace checks

Each lane runs the probe twice. Each complete stdout trace must equal the
independently generated **131-line** expectation, and repeated traces must
match exactly:

- **75 entry cases:** a 5-by-5 matrix in each of initial load and two reloads.
  Each argument ranges over null, invalid, full-width, high-bit and guarded
  buffer pointers. Manual calls through the PE entry must return zero
  `NTSTATUS`, preserve the stack/guards and leave buffers untouched.
- **30 stub catches:** all five unknown-signature stubs by name and ordinal,
  both normally and with retry hooks on initial load (20 calls), then by
  name on reload1 and ordinal on reload2 (five each). Exceptions must carry
  code `80000100`, flags `00000001`, two parameters and persistent exact
  `"wmilib.sys"` / export-name strings, including their terminating NULs.
- **10 retry cases:** a reversible `RaiseException` IAT hook returns twice,
  verifies unchanged argument-array and string pointers, then invokes the
  real function on call three. The IAT is restored after each catch. This
  tests retry-if-returned; it never resumes a noncontinuable exception.
- **Positive caller-SEH control:** a local native `RaiseException` call adds
  one catch, for **31 total catches**. Nested `__try`/`__finally` and outer
  `__except` verify abnormal finally execution, continuation, restored stack,
  inner/outer guards, string persistence after stack clobbering and again
  after all catches, plus continued entry and event usability. The success
  path uses neither VEH/`ExitProcess` nor `longjmp` to escape exceptions.
- **Lifecycle:** registered/resolved driver state on every load, repeat-load
  identity/refcount retention, joined worker threads, complete unregister on
  final unload and two reloads. No load/thread/unload event may invoke the
  driver entry as DLL startup. Completion records six loads/six unloads.

Successful stderr is **not empty or merely a module-path line**. After
checking/removing that exact lane-specific path, the harness requires the
ordered diagnostics for one `positive-control`, then the 30 stub calls:

| Architecture | Exact diagnostic count per trace | PC format per exception |
| --- | --- | --- |
| x64 | 31 | One 16-hex-digit PC |
| x86 WoW64 | 62 | A 16-hex-digit PC, then an 8-hex-digit PC |

WoW64 logs the 64-bit transition and then the 32-bit caller dispatch for each
exception. **Both diagnostics are checked and retained**, not deduplicated.
Only the absolute ASLR-dependent caller PCs become `<PC>`; the original
widths, nonzero address, x86 address-space bounds and numeric caller
consistency are checked first. The exact `(kernelbase.dll+XXXXXXXX)` offset,
function spelling, ordering, count and
`unimplemented function wmilib.sys.<name>, aborting` text remain checked,
and normalized stderr must repeat and match between lanes. CRLF is normalized
when reading text; unrelated stderr is not discarded.

## Controls must reject changed bytes

Both baseline and candidate lanes mutate separate copies:

| Control | Required rejection |
| --- | --- |
| Entry changes from zero return to nonzero | Exit 91; `DriverEntry status, stack cleanup or guards` |
| First export name changes | Exit 91; `wrong export name or ordinal` |
| `.rdata` module payload changes | Exit 91; `incorrect exception code/flags/parameters/string pointers` |
| Missing native path | Exit 91; `ordinary LoadLibraryA`, without builtin fallback |

**Baseline controls overlay the real installed file read-only.** Under `=b`,
Wine searches the installed builtin even when given a marked copy's absolute
path. The harness kills and waits for wineserver before binding each mutated
in-target copy over the architecture's installed path, before the next server
starts. A reported module path alone is not proof of consumed bytes. The host
installed files are never rewritten. Before removing the final overlay, the
harness again kills/waits; an unmarked, otherwise unchanged page-aligned
builtin is then loaded native-only and must fail ordinary loading with exit
91. This control distinguishes the candidate's deliberate sub-page driver
classification from simply stripping a marker.

## Confinement and artifacts

Shared `mpf-vga-runtime/tests/data/sandbox.rs` applies mandatory bounded
bubblewrap confinement to compilation, Wine/version/init, probe and cleanup
commands: read-only host and repository except `target/`, target-backed
`/tmp` and `/dev/shm`, masked `/run`, minimal `/dev`, no network, cleared
environment and null stdin. HOME, XDG state, prefixes and Cargo state stay
under `target/`. Trusted installed tools and no hostile concurrent repository
mutation are assumed. The fresh candidate build alone permits nested user
namespaces and mounts fresh `/proc`; an enclosing sandbox must permit this
and provide fresh procfs rather than a read-only `/proc` fallback.

The x86 caller-SEH helper preprocesses with Clang's GNU target, compiles the
result with `i686-pc-windows-msvc` (same Win32 C/stdcall ABI), removes only
optional `.sxdata` SafeSEH metadata, then uses MinGW linking plus a tiny
`dlltool` import library for `msvcrt.dll!_except_handler3`. This works around
Clang's i686 GNU SEH table-label problem; it patches no registration, scope
table, unwind code or runtime image. These probe dependencies are not native
wmilib runtime imports. x64 compiles directly with the Windows GNU target.

`dlltool` receives `--temp-prefix` with an **absolute in-target**
`handler-temp` prefix. Its default transient files otherwise land in the
current working directory even when the output archive is under `target/`;
the repository cwd is read-only in the sandbox. The explicit prefix keeps
those files writable under `target/` without weakening confinement or relying
on `TMPDIR` alone.

Evidence stays under `target/wmilib-runtime-live-oracle/{baseline,paired}-<pid>-<nonce>/`:
source hashes, pin, installed reference snapshot, expected trace, compile/link
logs, PE dump, fresh candidate/build logs, and per-lane raw stdout/stderr,
normalized stderr, controls, status files and summaries. Existing candidate
output is archived as `pre-build-wmilib.sys`; it is not accepted as the fresh
build. Every lane executes `wineserver -k` **and** `-w` on success/failure,
including before overlay changes; wait is attempted even if kill fails.
Repeated cleanup logs use `shutdown-*`, then `shutdown-N-*`.

Bounds are 600 seconds for the fresh candidate build, 100 for prefix init,
60 per probe, 30 for compile/link/helper steps, 10 for version/hash/PE steps
and 20 per shutdown command, with a three-second kill grace.

## Recorded evidence

Both full live suites pass in the inspected current logs:

- x64: `target/phase5-runner/wmilib-live-x64-final.log` — baseline, paired
  native comparison and source-derived helper: **3 passed**.
- x86 WoW64 PIC runtime with offline core rebuild:
  `target/phase5-runner/wmilib-live-x86-pic.log` — baseline, paired native
  comparison and source-derived helper: **3 passed**.

These runs cover repeated 131-line stdout traces, exact diagnostics (31 on
x64, 62 on x86), entry/SEH/retry/lifecycle checks, mutations and cleanup on
both architectures. They supersede the earlier x86 setup failures. Live
lanes were not rerun for this documentation update.

`target/phase5-runner/wmilib-pic-host-final-agent.log` records all **10 builder
regression tests** passing, including PIC shape and executable-relocation
rejection. `target/phase5-runner/wmilib-oracle-helper-tests.log` records
**16 host oracle tests passing**, with the two live tests ignored; that
expanded helper run is separate from the three-test live-suite logs.

Focused host checks, after the environment setup in `PORTING.md`:

```sh
/usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-wmilib-runtime/src/lib.rs -o target/wmilib-runtime-porting-check/runtime-tests
/usr/bin/timeout --kill-after=3s 30s target/wmilib-runtime-porting-check/runtime-tests
CARGO_MANIFEST_DIR=/home/neo/dev/mustum/crates/mpf-wmilib-runtime /usr/bin/timeout --kill-after=3s 60s rustc --edition=2021 --test crates/mpf-wmilib-runtime/tests/live_runtime_oracle.rs -o target/wmilib-runtime-porting-check/harness-tests
/usr/bin/timeout --kill-after=3s 30s target/wmilib-runtime-porting-check/harness-tests
```

These should run three runtime unit tests and 16 host harness tests, leaving
two live tests ignored. Host-only results do not demonstrate Windows assembly execution,
x86 compatibility, native Windows/kernel WMI behavior or a workspace coverage
pass.
