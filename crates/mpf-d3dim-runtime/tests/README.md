# Independent `d3dim.dll` Wine/native oracle

[`live_runtime_oracle.rs`](live_runtime_oracle.rs) is an independent Wine 11.22
oracle: it does not import the runtime implementation or portable model and does
not capture expected output from the candidate. Expectations are constructed
from the pinned spec, CRT/stub/loader sources, resource metadata, and a separate
audit of the exact installed i386 image.

Wine pin: **11.22**, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
Installed oracle: `/usr/lib/wine/i386-windows/d3dim.dll`, SHA-256
`3d47a03336de40cbb9e4ff1f75afd3e8b3544f8087c8ea48ae16d8c7e69dfeda`.
The oracle accepts **i686 only** and requires exact ordinary characteristics
**`0x140`** with prefer-native clear.

This is focused paired evidence for a **stub/entry/resource/loader-policy
contract**, not a Direct3D backend and not an aggregate live-suite pass. See
[the porting status](../PORTING.md) for implementation details and the complete
host/failure history.

## Running the paired oracle

From `/home/neo/dev/mustum`, the following foreground command reproduces the
fresh builtin/native pair through the bounded outer runner. Its label is new so
the retained `d3dim-paired-oracle-5.log` is not overwritten:

```sh
python3 -B target/phase5-runner/run.py 1200 d3dim-paired-oracle-repro \
  MPF_D3DIM_RUNTIME_LIVE=1 \
  MPF_D3DIM_RUNTIME_TARGET=i686-pc-windows-gnu \
  MPF_D3DIM_RUNTIME_BUILD_STD=1 \
  MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-d3dim-runtime \
  --test live_runtime_oracle native_d3dim_matches_wine -- --exact --ignored --nocapture
```

The runner's `K=V` arguments before `--` are significant. In particular,
omitting `MPF_D3DIM_RUNTIME_LIVE=1` does not run Wine. `MPF_CARGO` must name the
direct installed Cargo executable, and the paired i686 build requires
`MPF_D3DIM_RUNTIME_BUILD_STD=1`. The candidate build uses `--locked --offline`
and the canonical repository-local cache at
`target/version-runtime-live-runner/cargo-home`.

The selected test performs these steps in order:

1. Verify all 16 source hashes, the exact two-file d3dim source inventory, spec
   order, installed-image hash, PE characteristics, and resource bytes.
2. Compile the independent C probe and audit its imports so neither d3dim nor
   another backend can supply the observed behavior.
3. Run the installed builtin main/resource lanes and all 24 reference-policy
   cases.
4. Archive any previous output safely and build a fresh i686 candidate offline.
5. Run the candidate main/resource lanes and all 24 native-policy cases.
6. Require exact equality of builtin/native stdout and normalized stderr, then
   write `paired-summary.txt` only after complete success and cleanup.

A standalone build, a baseline alone, or the non-live helper tests is not the
paired proof.

## Export and entry observations

The probe checks 13 named code exports at ordinals 1–13 in literal spec order:

1. `D3DFree`
2. `D3DMalloc`
3. `D3DRealloc`
4. `Direct3DCreate`
5. `Direct3DCreateDevice`
6. `Direct3DCreateTexture`
7. `Direct3DGetSWRastZPixFmts`
8. `Direct3D_HALCleanUp`
9. `FlushD3DDevices2`
10. `FlushD3DDevices`
11. `PaletteAssociateNotify`
12. `PaletteUpdateNotify`
13. `SurfaceFlipNotify`

There are no forwarders, data exports, `NONAME` exports, or exported entry.
Imports are exactly kernel32 `DisableThreadLibraryCalls` and `RaiseException`.
Every stub is called by name and ordinal as an unknown-signature function. The
probe checks exception code `0x80000100`, noncontinuable flags `1`, two payload
parameters, persistent `d3dim.dll`/function strings, caller-SEH unwinding,
finally behavior, stack usability, and retry behavior. It does not invent a
signature or argument cleanup.

The entry matrix varies instance, reserved pointer, reason, and backend result,
with guard buffers and last-error/stack checks. Attach alone calls
`DisableThreadLibraryCalls`; its result is ignored and entry returns 1. Other
reasons do not call it and also return 1.

The installed image's entry RVA `0x1340` was inspected independently. Its
`__xi` slot is null; its `__xc` path through RVA `0x1440` sees `{-1, 0}` at
`0x3240` and returns without a callback; its `__xt` path through RVA `0x14a0`
sees a null head at `0x324c` and returns. Default `DllMain` is RVA `0x1310`.
These facts justify only the **verified no-op CRT effects of this exact
installed image**. The oracle does not require general CRT callback-list
execution or direct-entry byte identity.

## Trace, resource, and control contract

For each lane, two complete main probes must be identical to each other and to
the independently constructed expectation. Across the final builtin/native
pair, **each of the four main traces** has:

- **2,998 stdout lines**;
- **78 stub calls**, **79 catches** including one local positive control, and
  **26 retries**;
- **2,880 entry cases** over initial and two reload phases;
- **159 normalized stderr lines**: one retained loaded-module line plus all 158
  expected dispatcher lines.

Only the validated lane-specific module path and absolute ASLR PC are replaced.
No dispatcher line, caller module/offset, or export name is dropped. Raw and
normalized stderr are both retained.

Each lane also runs its resource probe twice. **Each resource stdout trace has
31 lines**, covering normal, datafile, and image-resource modes; first/repeat/
retained/reload observations; 12 full payload observations; queries; and
load/unload behavior. The resource inventory must contain exactly one neutral
**RT_VERSION/1/0** leaf. Its total resource extent is **1,024 bytes**, including
the exact **936-byte RT_VERSION payload** with SHA-256
`cbfa7067dd532f4b8a100635901eefddd93417bd9b9db9322dfb954c81f4b578`.
Version is **5.3.2180.14** and description is **Wine Direct3D Immediate Mode
Utility Functions**.

The builder normalizes only payload offsets **96, 132, and 872**, the three
valueless container type fields. The independent resource audit compares the
complete tree, metadata, payload, and padding rather than masking differences.

All final controls passed: local unwind control; repeated-trace equality;
wrong-resource-handle rejection; altered-version detection in all 12 leaves and
`VerQueryValueW`; altered-version positive rejection; altered-prefer, entry,
export, and payload rejection with complete exact stdout/stderr; unmarked
installed-reference native control; and missing-native error 126 with empty
stdout and no fallback. Loader attach, thread-notification suppression,
reload, release/retained-resource, unload, and thread lifecycle checks are part
of the main expectation.

## Real 24-case policy matrix per lane

[`data/policy.rs`](data/policy.rs) installs a native competitor in the fresh
prefix's real system directory and overlays a controlled builtin competitor
read-only over the actual installed DLL. It checks six override orders:

- `default` (with `WINEDLLOVERRIDES` removed);
- `n`, `n,b`;
- `b`, `b,n`;
- `disabled` (`d3dim=`).

Each order is tested with builtin prefer-native set/clear and native
prefer-native set/clear: **6 × 2 × 2 = 24 cases per policy lane**, or 48 cases
across the reference/native pair. Default selection depends on the **builtin
competitor's** bit: source builtin-clear selects builtin, while artificial
builtin-set selects native. The native image's own bit remains observable but
does not control default selection.

Every loaded winner must prove its identity using mapped builtin
marker/classification **and** a unique FNV1a64 fingerprint of the actual raw
64-byte DOS header, not a pathname alone. Exact characteristics, resource bytes,
query results, loader registration, unload, and stderr are checked. Disabled
cases require error 126. Fresh-prefix registry audits reject applicable d3dim
overrides, and prefix installation unlinks leaf symlinks/hardlinks rather than
truncating their targets.

## Sandbox, cleanup, and final retained evidence

Every Wine, wineserver, compiler, Cargo, and setup-tool invocation is bounded and
confined with bwrap. Wine lanes have private target-local prefix/HOME/XDG/tmp/shm,
read-only host/source and test inputs, no network, cleared environment, and null
stdin. `XDG_RUNTIME_DIR=/tmp/run` is backed by a private short mode-0700 path.
Policy prefix initialization requires strictly empty stdout and stderr. Cleanup
always attempts wineserver **kill and wait**, including failure paths, and the
harness fails closed below 4 GiB free space.

Final evidence is retained at:

- `target/d3dim-oracle-work/paired-5-1797699898076465789/`
- `target/phase5-runner/d3dim-paired-oracle-5.log`

The log records **1 passed in 69.54 s**. The artifact invocation audit counts
**231 invocations: 80 Wine, 120 wineserver, and 31 other confined tool/build
commands; all 231 use bwrap**. There are **60 kill/wait pairs total**: 26 per
policy lane, seven builtin session-boundary pairs, and one native final pair.
Both policy summaries record 24 passing cases. The final run has no unexplained
diagnostics; expected stub dispatcher diagnostics are retained and normalized as
described above.

The candidate at `target/d3dim-runtime/i686/d3dim.dll` and the final
`fresh-candidate.dll` are **17,502 bytes**, SHA-256
`eabe2ff416ec297a178608a951d430b0b9fa5edfc3f278eb62116914da2ed61f`.
This identity differs from the installed oracle; the proof is observed contract
parity, not whole-file or direct-entry identity.

An independent final **read-only audit** of the retained artifacts passed all
trace, resource, PE, identity, and sandbox checks and verified all 16 source
hashes below.

### Failed paired attempts retained

| Log | Outcome |
| --- | --- |
| `target/phase5-runner/d3dim-paired-oracle-1.log` | Runner `K=V` opt-in was omitted; test stopped before Wine with `set MPF_D3DIM_RUNTIME_LIVE=1`. |
| `target/phase5-runner/d3dim-paired-oracle-2.log` | After builtin/reference-policy success, bwrap failed to create `/build` on the read-only root. Artifacts: `target/d3dim-oracle-work/paired-5-1797699148544689132/`. |
| `target/phase5-runner/d3dim-paired-oracle-3.log` | Offline Cargo resolution lacked `thiserror` in the isolated cache. Artifacts: `target/d3dim-oracle-work/paired-5-1797699222934857254/`. |
| `target/phase5-runner/d3dim-paired-oracle-4.log` | Test passed in 69.81 s, but audit found two Wayland socket-path errors in each policy `prefix-init.stderr`; fixed with short `XDG_RUNTIME_DIR=/tmp/run` and strict empty policy-init output checks. Artifacts: `target/d3dim-oracle-work/paired-199-1797699312262853527/`. |
| `target/phase5-runner/d3dim-paired-oracle-5.log` | Final pass with no unexplained diagnostics. |

Earlier host setup failures are retained in `d3dim-host-runtime.log`
(standalone auto-compilation of `helper_tests.rs`) and
`d3dim-host-runtime-2.log` (policy fixture `AlreadyExists`). Initial Clippy
findings remain in `d3dim-clippy-runtime.log` (`single_element_loop`) and
`d3dim-clippy-xtask.log` (`chunks_exact_to_as_chunks`). Final host, Clippy,
build, and regression results are indexed in [PORTING.md](../PORTING.md#final-paired-and-host-evidence).

## All 16 checked SHA-256 pins

These are the literal `SOURCES` pins in [`live_runtime_oracle.rs`](live_runtime_oracle.rs).
Paths are relative to `target/wine/`; setup runs `sha256sum` and requires an
exact match for every row.

| # | Pinned source | SHA-256 |
| ---: | --- | --- |
| 1 | `dlls/d3dim/Makefile.in` | `83fac224dae2609c5dedd7c237b50b3be769ce4ca43767accabfc8bd64d28cdb` |
| 2 | `dlls/d3dim/d3dim.spec` | `9a1c4796499f7adb8bc7c1ad8831ef33f6f0c55b2e75d8c1e81d156858545eff` |
| 3 | `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| 4 | `libs/winecrt0/crt_dllmain.c` | `3de7afca3674f57ccbc0f9307c0ea4df9ce9084bb5fbbcf41d3a5b1c6bf9c406` |
| 5 | `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| 6 | `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| 7 | `dlls/ntdll/loader.c` | `597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f` |
| 8 | `dlls/ntdll/unix/loadorder.c` | `6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d` |
| 9 | `dlls/ntdll/unix/loader.c` | `59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b` |
| 10 | `dlls/ntdll/unix/virtual.c` | `a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe` |
| 11 | `server/mapping.c` | `324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074` |
| 12 | `include/common.ver` | `912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0` |
| 13 | `include/ntverp.h.in` | `a074483cfd35210216b27a4c61f25836687155e5a697d4dca68e6c42c74fe0c0` |
| 14 | `include/verrsrc.h` | `9f65715106cf02a4635a900be64971e1b442e91b1597132701f29d12038fbe0b` |
| 15 | `tools/makedep.c` | `40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50` |
| 16 | `tools/wrc/genres.c` | `cd347870e341ebdd27a8142b4e21fd91e83ed85f59c1532df3d9b283c12c4666` |
