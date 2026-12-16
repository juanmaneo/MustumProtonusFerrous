# Native `fontsub.dll` port

## Scope and pinned source

**Status: partial.** The pinned Wine non-logging paths are implemented on
x86/x64, subject to the evidence limits below. This is not real font subsetting
or a whole-Phase-5/coverage completion claim. Other architectures are unsupported.
Wine's argument `FIXME` diagnostic is not implemented; that runtime behavior gap
keeps the component partial. Candidate-only exception tests are not Wine-parity evidence.

Reference: Wine **11.22**, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:

- `dlls/fontsub/main.c`, `fontsub.spec`, `Makefile.in`, and `include/fontsub.h`.
- `libs/winecrt0/dll_main.c` and `stub.c` for default attachment and stub raising.

`src/lib.rs` implements the native boundary independently of the portable
[`mpf-fontsub` model](../mpf-fontsub/PORTING.md). The Windows static library is
`no_std`, needs no Rust allocator, TLS or runtime initialization, and is linked
by `xtask/src/fontsub_dll.rs` using shared mechanics in `xtask/src/version_dll.rs`.
Non-Windows builds are inert except for host tests. Native OS/CRT dependencies
remain external: `kernel32` supplies `DisableThreadLibraryCalls`/`RaiseException`,
and `ucrtbase` supplies `memcpy`; this is not a replacement for those DLLs.

## ABI and behavior

`CreateFontPackage` is **cdecl, 17 arguments**, not stdcall. In order:
`src`, `src_len`, `dest`, `dest_len`, `written`, `flags`, `face_index`, `format`,
`lang`, `platform`, `encoding`, `keep_list`, `keep_len`, `allocproc`,
`reallocproc`, `freeproc`, `reserved`. The seven scalar options are `u16`;
`src_len`, both length outputs and the return value are `u32` (`ULONG`) even on
x64. Pointers and allocator `size_t` have native pointer width. Wine's `.spec`
uses `long` argument slots; that does not change the C header's `unsigned short`
parameter types.

The production Create entry is entirely **naked assembly**, declared
`extern "C-unwind"`: allocator/CRT exceptions and native faults can reach caller
SEH without crossing a Rust-generated panic-abort boundary. x64 saves modified
nonvolatile registers with explicit, handler-free unwind metadata, aligned
shadow space and a canonical epilogue. x86 saves/restores EBP/EBX/ESI/EDI, keeps a
stable frame while aligning calls, and returns without popping caller arguments.
The ordinary Rust Create body is a **host-test model only**, not production code.

The body preserves the source's raw operation order:

1. Reject any format other than `TTFCFP_SUBSET` (0) with `ERR_GENERIC` (1000),
   without dereferencing pointers, invoking callbacks or changing outputs.
2. Call the cdecl allocator once with `src_len`, including zero, and store its
   result in `*dest` **before** testing for null.
3. On null, return `ERR_MEM` (1005); lengths and source remain untouched.
4. Otherwise call native `memcpy(*dest, src, src_len)`, then store `src_len` in
   `*dest_len`, then in `*written`, and return `NO_ERROR` (0).

This is **copy-through fallback**, not parsing, validation, compression, glyph
selection, TTC handling or actual subsetting. All other options, `keep_list`,
`reallocproc`, `freeproc` and `reserved` are ignored. Allocation ownership stays
with the caller; the DLL never reallocates or frees it. Callback slots stay raw
until needed, so unusable callbacks are harmless on the rejected-format path.
There is no eager pointer validation or conversion of faults into error codes;
valid buffers and native `memcpy` preconditions remain the caller's obligation.
Legal source/output aliases observe the ordering above; overlapping copy buffers
are not promised. No `SetLastError` is added: rejection preserves it, while an
allocator's last-error change survives the tested allocation/copy paths.

`MergeFontPackage` is Wine's **unknown-signature stub**, not a merge operation.
Its naked entry reads/pops no caller arguments and repeatedly calls
`RaiseException(0x80000100, 1, 2, args)`, where the two pointer-sized arguments
point to persistent NUL-terminated `fontsub.dll` and `MergeFontPackage` strings.
The exception is noncontinuable; if the API returns, the loop retries. x64 has
explicit Windows unwind metadata; x86 uses caller SEH registration. Neither a
Rust panic nor a returned model record substitutes for native exception dispatch.
The nonexported loader entry disables thread notifications on process attach,
ignores that API's failure, and always returns true.

Both `fontsub.def` and `fontsub-i686.def` expose exactly:

| Ordinal | Name | Link policy |
| --- | --- | --- |
| 1 | `CreateFontPackage` | cdecl, public |
| 2 | `MergeFontPackage` | `PRIVATE` stub |

`PRIVATE` excludes the symbol from a generated import library; it does **not**
hide the PE export or prevent `GetProcAddress` by name or ordinal. There is no
PE `PRIVATE` bit. The harness audits both linker definitions and actual exports.
Wine's generated i686 definition spells the stub `MergeFontPackage@0`; this is
not evidence of a known zero-argument stdcall signature. The candidate's PE
names remain undecorated, with no aliases, forwarders or exported loader entry.

## Build and reproduce

Run from `/home/neo/dev/mustum`, using already-installed tools and the existing
preseeded cache. Keep all writable state in the checkout:

```sh
mkdir -p target/fontsub-runtime-porting-check/home target/fontsub-runtime-porting-check/tmp target/fontsub-runtime-porting-check/xdg
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/bin:/bin
export RUSTC=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc
export HOME=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/home
export CARGO_HOME=/home/neo/dev/mustum/target/version-runtime-live-runner/cargo-home
export CARGO_TARGET_DIR=/home/neo/dev/mustum/target
export TMPDIR=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/tmp
export TMP=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/tmp
export TEMP=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/tmp
export XDG_CONFIG_HOME=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/xdg
export XDG_CACHE_HOME=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/xdg
export XDG_DATA_HOME=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/xdg
export XDG_STATE_HOME=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/xdg
export XDG_RUNTIME_DIR=/home/neo/dev/mustum/target/fontsub-runtime-porting-check/xdg
chmod 700 target/fontsub-runtime-porting-check/xdg
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1 CARGO_NET_OFFLINE=true
unset RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER RUSTC_BOOTSTRAP

cargo xtask fontsub-dll
cargo xtask fontsub-dll --target i686-pc-windows-gnu --build-std
```

For a locked outer Cargo invocation, expand the alias as
`cargo run --locked --offline -p xtask -- fontsub-dll` (append the same i686
options). Default/explicit `x86_64-pc-windows-gnu` produces
`target/fontsub-runtime/fontsub.dll`; i686 produces
`target/fontsub-runtime/i686/fontsub.dll`.

Requirements: Rust supporting the naked assembly, installed x64 Windows GNU
`core`, `/usr/bin/timeout`, and matching MinGW GCC/import libraries. i686 can
omit `--build-std` if its target `core` is installed; otherwise that flag uses
installed `library/core` and `library/vendor` sources offline. It is rejected
for x64. The builder creates isolated packages/lockfiles under each target lane,
references the real source without copying it, and scopes `RUSTC_BOOTSTRAP=1`
and vendor replacement to the core-build subprocess. It does not install tools,
rewrite installed sources or update the workspace lockfile. Linking uses
`-nostdlib`, explicit loader entries, disabled automatic exports and timestamps,
and disables stdcall fixups on i686.

The Linux live test additionally requires `/usr/bin/bwrap` with working user
and network namespaces (mandatory, no unconfined fallback), Wine/winebuild
**11.22**, wineserver, matching MinGW GCC/objdump and Clang (saved runs used
23.1.5). The default Wine executable is **`/usr/bin/wine`**. i686 needs new-WoW64,
objcopy and dlltool. Its SEH helper preprocesses GNU headers, compiles with the
MSVC target, removes optional `.sxdata`, and imports `_except_handler3` from
`msvcrt.dll`; this workaround changes the helper, not the candidate DLL.
Populate only the four fontsub/header reference files above at the exact commit
under `target/wine/`; `PINNED_SOURCES` in `tests/live_runtime_oracle.rs` contains
the required SHA-256 values and the harness verifies all four before comparison.
No full Wine checkout or download during testing is required.

With the same environment (leave `MPF_FONTSUB_RUNTIME_BUILD_STD` unset for x64):

```sh
MPF_FONTSUB_RUNTIME_LIVE=1 MPF_FONTSUB_RUNTIME_TARGET=x86_64-pc-windows-gnu cargo test --locked --offline -p mpf-fontsub-runtime --test live_runtime_oracle -- --ignored --nocapture
MPF_FONTSUB_RUNTIME_LIVE=1 MPF_FONTSUB_RUNTIME_TARGET=i686-pc-windows-gnu MPF_FONTSUB_RUNTIME_BUILD_STD=1 cargo test --locked --offline -p mpf-fontsub-runtime --test live_runtime_oracle -- --ignored --nocapture
```

The test is ignored by default and requires the exact `LIVE=1` opt-in. Executable
path overrides are `MPF_WINE`, `MPF_WINESERVER`, `MPF_WINEBUILD`, `MPF_MINGW_GCC`,
`MPF_MINGW_OBJDUMP`, `MPF_CLANG`, `MPF_MINGW_OBJCOPY`, `MPF_MINGW_DLLTOOL` (not
shell argument strings). MinGW overrides affect probes, not the builder's GCC.
The harness requires an absolute installed Cargo path embedded at compile time
and uses the target-local cache above. Every child environment is cleared and
rebuilt: PATH is `/usr/bin:/bin`, with only Cargo's directory prepended for the
candidate build. Wine's child `WINESERVER` is explicitly set to the selected
executable. Both lanes use fresh **win64** prefixes, not a win32 prefix. The
harness snapshots the candidate, enforces native-only `fontsub=n` versus
builtin-only `fontsub=b`, checks absolute loaded paths and PE architecture, and
has no static fontsub import.

Every harness child, including the candidate builder, runs through timeout and
bubblewrap: read-only host root, writable repository, private user/network
namespaces with capabilities dropped and further user namespaces disabled.
`/run` is masked by an empty read-only target directory; `/tmp` and `/dev/shm`
are backed by per-run/per-session target directories. `/dev` is otherwise masked
read-only except for `/dev/null`. Init, probes and shutdown reuse each session's
backing directories, containing Wine's hard-coded `/tmp` sockets as well as
HOME/XDG/cache/temp/prefix state. A confinement preflight must succeed first.

**Filesystem writes stay inside the repository assuming trusted tools and no
adversarial concurrent repository modification.** Canonical-path checks and
exclusive new artifact creation reject escapes/collisions, but do not defend
against concurrent symlink/mount replacement. The entire repository is writable
inside the sandbox; intended artifacts stay under `target/`, not by making the
source tree read-only. This is write confinement, not read isolation or a
malicious-tool security guarantee. Standalone `cargo xtask` commands above do
not themselves acquire the live harness's sandbox.

Logs, statuses, PE dumps, source hashes, definitions and full traces/diffs remain
under `target/fontsub-runtime-live-oracle/<pid>/`. Both sessions perform
wineserver kill **and** wait, including on failure.

## Evidence and test limits

Inspected successful saved runs under `target/fontsub-runtime-live-oracle/`:

| Run | Lane | Wine builtin | Candidate |
| --- | --- | --- | --- |
| `1349232` | x64 | 78 main + 8 SEH = **86** | 78 main + 12 SEH = **90** |
| `1349958` | i686, `build_std: true` | 78 main + 8 SEH = **86** | 78 main + 12 SEH = **90** |

That is **352 observed rows total**, not 352 API calls or all differential
comparisons. Each main probe retains **60 baseline Create calls** (30 by name,
30 by ordinal: 12 rejections, 12 allocation failures, 28 copies, 8 aliases).
The 78 rows also include 14 export/summary rows and four register-test rows.
Register tests add **six actual Create calls on x64, four on x86**, so main-process
totals are 66 and 64 respectively; the legacy `calls=60` summary counts only the
baseline. Main cases cover zero-length allocation, `u32::MAX` allocation failure,
ignored arguments, callbacks/last-error, output widths, copies and legal aliases.

The assembly register trampoline checks eight nonvolatile GPRs and XMM6–XMM15
on x64, or EBP/EBX/ESI/EDI on x86, before restoring its own caller's registers.
By both lookup modes, detector controls deliberately corrupt a GPR (and an XMM
register on x64) **after** an actual Create call and require rejection. These
controls establish that the register check detects corruption, not that the DLL
itself corrupted a register.

The eight common SEH rows are one local positive control, **four actual Merge
calls** (name/ordinal × normal/retry), **two allocator-exception Create calls**
(name/ordinal), and one summary. Both architectures match Wine for allocator
exception `0xe0424653`: destination, lengths and buffer remain untouched, caller
SEH catches it, abnormal `finally` executes, stack/guards survive, and execution
continues. Both Merge retry cases temporarily hook the DLL's `RaiseException`
IAT: return twice, then delegate the third call to real dispatch, without resuming
a noncontinuable exception. Stub strings remain valid after stack clobbering.

The candidate has **four additional, independently required native-only rows**,
two per lookup mode; these are **not Wine comparisons**:

- `memcpy-native`: temporarily hook the candidate's `memcpy` IAT to raise
  `0xe0424653`; destination is already stored, lengths/buffer are untouched,
  and the hook is restored afterward.
- `length-fault-native`: after the real copy, a null `dest_len` causes a native
  write access violation (`0xc0000005`, address zero); destination/buffer are
  populated and `written` remains untouched.

Each of these also requires real caller catch/finally/continuation and intact
stack/guards. There are **7 builtin and 11 candidate catches**, each followed by
a rejected-format Create usability call outside the main matrix. The legacy
`catches=5` summary counts only the local control and Merge calls.

For both runs, confinement/build/main/SEH/shutdown statuses are zero and all six
expected/comparison `.diff` files are empty. Full main and side-specific SEH
traces match their independently generated expectations. Only after validating
the entire 12-row candidate SEH trace does the harness remove the four exact
native-only rows to compare `candidate/unwind-common.trace` with the builtin;
empty `unwind-comparison.diff` is **not** equality of the full 8/12-row traces.
Loaded paths identify the candidate snapshot and `system32` (x64) or `syswow64`
(i686) builtin. These finite checks support the scoped implementation status,
not arbitrary fault equivalence, real subsetting, other architectures, Microsoft
DLL parity, or replacement of external native dependencies.

Focused host checks, using the environment above:

```sh
cargo test --locked --offline -p mpf-fontsub -p mpf-fontsub-runtime
cargo test --locked --offline -p xtask fontsub_dll::tests
```

`src/lib.rs` tests its Rust ordering model and loader behavior;
`tests/data/host-contract.rs` tests exact/common/native-only trace validation,
lane/PE/definition/path checks and sandbox command construction. The builder
tests both link lanes and offline isolation. Host success does not execute the
production assembly or substitute for the explicitly opted-in live test.
