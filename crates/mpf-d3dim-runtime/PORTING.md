# Native `d3dim.dll` (i686 only)

Reference: Wine **11.22**, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. The pinned inputs are
[`dlls/d3dim/Makefile.in`](../../target/wine/dlls/d3dim/Makefile.in) and
[`d3dim.spec`](../../target/wine/dlls/d3dim/d3dim.spec), plus the shared
`libs/winecrt0/{crt_dllmain.c,dll_main.c,stub.c}`, loader, import, and version
resources listed with their SHA-256 pins in [the oracle README](tests/README.md#all-16-checked-sha-256-pins).
The pinned `dlls/d3dim` inventory contains exactly `Makefile.in` and `d3dim.spec`;
there are no d3dim C sources to port.

**Status:** the focused i686 builtin/fresh-native paired oracle passed, followed
by a successful independent read-only audit of the retained evidence. This is a
completed **stub/entry/resource/loader-policy port**, not a Direct3D backend.
It is focused paired proof, **not aggregate live-suite proof**.

## Export, stub, import, and entry contract

The [runtime](src/lib.rs) and [i686 definition](d3dim-i686.def) expose exactly
13 named, unknown-signature exception stubs. Ordinals follow literal spec order,
not alphabetical name order:

| Ordinal | Export | Runtime symbol |
| ---: | --- | --- |
| 1 | `D3DFree` | `mpf_D3DFree` |
| 2 | `D3DMalloc` | `mpf_D3DMalloc` |
| 3 | `D3DRealloc` | `mpf_D3DRealloc` |
| 4 | `Direct3DCreate` | `mpf_Direct3DCreate` |
| 5 | `Direct3DCreateDevice` | `mpf_Direct3DCreateDevice` |
| 6 | `Direct3DCreateTexture` | `mpf_Direct3DCreateTexture` |
| 7 | `Direct3DGetSWRastZPixFmts` | `mpf_Direct3DGetSWRastZPixFmts` |
| 8 | `Direct3D_HALCleanUp` | `mpf_Direct3D_HALCleanUp` |
| 9 | `FlushD3DDevices2` | `mpf_FlushD3DDevices2` |
| 10 | `FlushD3DDevices` | `mpf_FlushD3DDevices` |
| 11 | `PaletteAssociateNotify` | `mpf_PaletteAssociateNotify` |
| 12 | `PaletteUpdateNotify` | `mpf_PaletteUpdateNotify` |
| 13 | `SurfaceFlipNotify` | `mpf_SurfaceFlipNotify` |

In particular, **`FlushD3DDevices2` is @9 and `FlushD3DDevices` is
@10**, preserving spec order. The PE's sorted name table does not renumber these slots.

Each naked i686 stub raises `RaiseException(0x80000100, 1, 2, args)` and retries
without returning or guessing caller-argument cleanup. The two payload pointers
remain stable and identify persistent NUL-terminated `d3dim.dll` and exact export
name strings; the `RaiseException` IAT slot is reread on every retry. Caller SEH
can unwind through the noncontinuable exception.

Imports are exactly two functions from `kernel32.dll`:
`DisableThreadLibraryCalls` and `RaiseException`. There is **no x64 target**, no
forwarder, data export, `NONAME` export, exported entry, module C implementation,
logger, allocator/TLS CRT support, builtin marker, or prefer-native flag.

The nonexported `mpf_d3dim_entry` implements the default `DllMain` contract: on
reason exactly `DLL_PROCESS_ATTACH` (1), it calls
`DisableThreadLibraryCalls(module)`, ignores that call's result, and returns 1;
for every other reason it makes no call and still returns 1. It does not access
`reserved`.

The exact installed i386 image was audited separately before defining the entry
expectation. Its installed-oracle SHA-256 is
`3d47a03336de40cbb9e4ff1f75afd3e8b3544f8087c8ea48ae16d8c7e69dfeda`.
At entry RVA `0x1340`, its real `__xi`/`__xc`/`__xt` ranges have no additional
observable callback effect: `__xi` is null; `__xc` reaches RVA `0x1440`, sees
`{-1, 0}` at `0x3240`, and returns without a callback; `__xt` reaches RVA
`0x14a0`, sees a null head at `0x324c`, and returns. Default `DllMain` is at RVA
`0x1310`. The port therefore implements default `DllMain` **plus the verified
no-op CRT effects of this exact installed image**. It does not implement general
`DllMainCRTStartup` callback lists, infer callbacks from the source inventory,
or claim direct-entry/whole-image byte identity.

## PE identity, resource, and loader policy

The candidate is an ordinary i686 PE32 DLL with exact ordinary
`DllCharacteristics` **`0x140`**; Wine's prefer-native bit `0x10` is clear.
Only `i686-pc-windows-gnu` is accepted by both runtime and builder.

| Image | Size | SHA-256 |
| --- | ---: | --- |
| Candidate `target/d3dim-runtime/i686/d3dim.dll` | **17,502 bytes** | `eabe2ff416ec297a178608a951d430b0b9fa5edfc3f278eb62116914da2ed61f` |
| Installed oracle `/usr/lib/wine/i386-windows/d3dim.dll` | 45,337 bytes | `3d47a03336de40cbb9e4ff1f75afd3e8b3544f8087c8ea48ae16d8c7e69dfeda` |

The fresh paired candidate has the same candidate size and hash. Different
candidate/oracle hashes are expected; behavioral pairing is not byte identity.

The source-owned [`d3dim.rc`](d3dim.rc) produces exactly one neutral
**RT_VERSION (16) / id 1 / language 0** resource. The complete resource extent
is **1,024 bytes**: an 88-byte directory/leaf tree followed by the exact
**936-byte** version payload. Payload SHA-256 is
`cbfa7067dd532f4b8a100635901eefddd93417bd9b9db9322dfb954c81f4b578`.
File and product version are **5.3.2180.14**, and `FileDescription` is exactly
**Wine Direct3D Immediate Mode Utility Functions**. Fixed fields, all strings,
schema, alignment, and padding are checked byte-for-byte.

The [builder](../../xtask/src/d3dim_dll.rs) validates the complete resource COFF
object and tree before and after normalization. Normalization changes **only
payload offsets 96, 132, and 872**, the low bytes of the three valueless
container type words (`1 -> 0`) needed to match WRC. No length, padding, payload,
or other resource byte is normalized. The linked PE is validated and installed
without PE flag or checksum normalization.

The loader-policy oracle runs real system-directory competition, not just forced
`d3dim=b`/`d3dim=n` API checks. Each policy lane covers **24 cases**: six orders
(`default`, `n`, `n,b`, `b`, `b,n`, `disabled`) times builtin prefer-bit set/clear
times native prefer-bit set/clear. With the source builtin bit clear, `default`
selects builtin; artificially setting the builtin bit selects native. The native
candidate's own bit does not control default selection. Explicit orders and
`disabled` follow the pinned loader policy. Winner checks require the mapped
marker/classification, a unique raw 64-byte DOS-header fingerprint, exact
characteristics, complete version bytes/query behavior, and load/unload
observations.

## Reproduction

Run from `/home/neo/dev/mustum` in the foreground only when intending to run the
sandboxed Wine test and fresh offline build. This command uses a new log label so
it does not overwrite the retained final log:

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

The test requires the pinned installed Wine 11.22 image, matching i686 MinGW
tools, Clang, bubblewrap, and the repository-local offline Cargo cache. It runs
the installed builtin lane and policy matrix, builds a fresh candidate offline,
then runs the native lane and policy matrix. It never substitutes a stale DLL
for a failed build. See [the test README](tests/README.md) for trace, control,
and confinement details.

## Final paired and host evidence

Final paired evidence:

- Artifacts: `target/d3dim-oracle-work/paired-5-1797699898076465789/`
- Test log: `target/phase5-runner/d3dim-paired-oracle-5.log`
- Result: **1 passed, 0 failed, 29 filtered out, 69.54 s**
- Summary: `paired-summary.txt` in the artifact directory

Each of the **four main traces** (`main-0` and `main-1` in each of the builtin
and native lanes) matched the source-derived expectation exactly: **2,998 stdout
lines, 78 stub calls, 79 catches including one local control, 26 retries, and
159 retained normalized stderr lines**. Each trace also records 2,880 entry
cases across initial/reload phases. Each of the four repeated resource stdout
traces has **31 lines**. All entry/SEH/retry/loader/lifecycle checks and all
positive and negative controls passed, including wrong resource handle,
altered version/query, altered prefer/entry/export/payload, native-reference,
and missing-native no-fallback controls. Normalization retains every dispatcher
line, caller module/offset, and export name; only the validated loaded path and
absolute ASLR PC are masked. The final run had **no unexplained diagnostics**.

Both policy lanes passed all **24 cases per lane**. The retained invocation
records contain **231 total invocations: 80 Wine, 120 wineserver, and 31 other
confined setup/build/tool commands; all 231 use bwrap**. There are **60
kill/wait pairs total**: 26 per policy lane (52), seven builtin session-boundary
pairs, and one native final pair. Cleanup attempts both kill and wait rather than
short-circuiting.

The independent final **read-only audit** passed all retained
trace/resource/PE/identity/sandbox checks and all **16 source hashes**. Host and
regression logs under `target/phase5-runner/` record:

| Log | Recorded final result |
| --- | --- |
| `d3dim-host-runtime-5.log` | **3 runtime + 28 oracle-helper tests passed**; 2 live tests ignored in this non-live host run |
| `d3dim-host-xtask.log` | Focused xtask: **16 passed** |
| `d3dim-clippy-runtime-final.log`, `d3dim-clippy-xtask-2.log` | Final strict Clippy runs passed |
| `d3dim-native-build.log` | Offline i686 native build passed |
| `d3dim-evidence-audit.log` | Independent final retained-artifact audit passed |
| `d3dim-nine-dll-regression.log` | Expanded runtime/oracle/xtask regression: **777 passed**; known hanging watch test skipped/filtered, not counted as passing |
| `d3dim-nine-model-regression.log` | Portable model regression: **40 passed** |

These host totals do not turn the single focused paired test into an aggregate
live-suite result.

## Failed attempts and fixes (retained)

No failed attempt is hidden by the final pass. The logs and artifacts remain
separate:

| Attempt | Actual result and resolution |
| --- | --- |
| `d3dim-paired-oracle-1.log` | The opt-in environment was not passed through the runner as `K=V` arguments. The test stopped at `set MPF_D3DIM_RUNTIME_LIVE=1`; **no Wine ran**. |
| `d3dim-paired-oracle-2.log`; artifacts `target/d3dim-oracle-work/paired-5-1797699148544689132/` | After the builtin lane and reference-policy matrix, the candidate build failed because bwrap could not create `/build` on the read-only root (`build-candidate.stderr`). The build mount was moved below writable `/tmp` with a read-only source bind and dedicated output bind. |
| `d3dim-paired-oracle-3.log`; artifacts `target/d3dim-oracle-work/paired-5-1797699222934857254/` | The offline build failed because the isolated Cargo cache lacked `thiserror` (required by `mpf-atl`). Offline cache seeding was corrected; network access was not enabled. |
| `d3dim-paired-oracle-4.log`; artifacts `target/d3dim-oracle-work/paired-199-1797699312262853527/` | The test itself passed in 69.81 s, but audit found **two Wayland socket-path errors in each of the two policy `prefix-init.stderr` files**. The main-lane init files were empty. `XDG_RUNTIME_DIR=/tmp/run` now uses a short private mode-0700 path, and policy setup strictly requires empty init stdout and stderr. This attempt was not treated as the clean final proof. |
| `d3dim-paired-oracle-5.log`; artifacts `target/d3dim-oracle-work/paired-5-1797699898076465789/` | Final paired run and audit passed with no unexplained diagnostics. |

Earlier host setup failures also remain retained. `d3dim-host-runtime.log`
shows `helper_tests.rs` incorrectly auto-compiled as a standalone test crate,
causing unresolved `super` and oracle-symbol errors; it is now included as a
module of the explicit `live_runtime_oracle` test with automatic test discovery
disabled. `d3dim-host-runtime-2.log` shows an `AlreadyExists` failure in the
policy fixture `prefix_install_rejects_every_aliased_directory_before_touching_files`;
the fixture setup was corrected and the final host log passes.

Initial strict Clippy logs also remain: `d3dim-clippy-runtime.log` found
`single_element_loop`, and `d3dim-clippy-xtask.log` found two
`chunks_exact_to_as_chunks` issues. Those findings were fixed; the final logs
named above pass. None of these earlier failures is represented as a successful
run.

## Scope limit

“Ported” here means the 13 stubs, nonexported entry behavior for the pinned
image, exact version resource, ordinary native PE identity, and tested Wine
loader-selection contract. Every export remains an exception stub. No Direct3D
immediate-mode function, allocator, device, texture, palette, surface, or other
backend is implemented, and no claim is made for other DLLs or an aggregate live
suite.
