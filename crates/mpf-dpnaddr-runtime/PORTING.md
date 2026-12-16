# Native `dpnaddr.dll` porting status

## Scope: partial

This crate packages an x86/x64 **native PE data-only forwarder** for the Wine
11.22 `dpnaddr.dll` contract. It contains no Rust DLL implementation or function
body. The saved live tests exercise the forwarder into **installed Wine's builtin
`dpnet.dll`**, not a Rust `dpnet` DLL. The Rust `crates/mpf-dpnet` is only a
partial portable model of `address.c`: it omits COM plumbing and creation, DLL
entry points, networking, and other `dpnet` sources, among other behavior.
**The alias cannot be declared complete until it resolves into an actual, fully
ported `dpnet` and that integration is validated.** A forwarder by itself cannot
supply the target's behavior or guarantee that the target is available.

## Source and PE contract

The runtime metadata identifies Wine 11.22 commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583` as its source reference. The
inspected `target/wine/dlls/dpnaddr/dpnaddr.spec` contains exactly:

```text
@ stdcall DirectPlay8AddressCreate(ptr ptr ptr) dpnet.DirectPlay8Create
```

Its `Makefile.in` specifies `MODULE = dpnaddr.dll`, `-Wb,--data-only`, the
description `Wine DpnAddr dll`, product version `5,3,2600,2180`, and only the
spec as a source. Before creating its artifacts, the live test reads
`target/wine/dlls/dpnaddr/dpnaddr.spec` and `Makefile.in` and requires their
contents to exactly match its embedded pinned Wine 11.22 source strings; missing
or different files fail the test. A full Wine checkout is not required. This
checks file contents, not Git revision or provenance independently.

`dpnaddr.def` realizes the spec as the sole named export,
`DirectPlay8AddressCreate` at ordinal **1**, with the exact PE forwarder string
`dpnet.DirectPlay8Create`. The source spec leaves the ordinal unspecified;
winebuild assigns 1, which the definition states explicitly. There is no public
decorated x86 alias. The source signature is three pointers with `stdcall` on
x86; x64 uses the Windows x64 ABI. `crates/mpf-dpnaddr` separately models this
inventory, argument sizing and data-only rule; it is not linked into this DLL.

`dpnaddr.rc` supplies neutral-language `RT_VERSION`, ID 1: fixed file and
product versions `5.3.2600.2180`, file type DLL, zero file flags, and string
table `040904B0` (English US, Unicode/1200). It includes description
`Wine DpnAddr dll`, product name `Wine 11.22`, internal/original name
`dpnaddr.dll`, and the file/product version strings. The builder normalizes
three version-container type fields emitted by windres to match Wine's wrc;
it does not replace their string data.

`xtask/src/dpnaddr_dll.rs` links only the definition and resource using
`/dll /noentry /nodefaultlib`. The candidate PE audit checks machine and PE
format, zero entry point and code size, no executable section or import or
delay-import directory, one named export at base ordinal 1, the forwarder
RVA/string, and the neutral-language version resource tree and selected values. `dpnet` is a **loader-resolved forward target**, not a static import;
its dependencies and behavior remain external. This is a semantic/selected
resource comparison, not a claim of byte-for-byte equality of whole DLLs.

## Build

From the repository root, the minimum builder tools are host Rust/Cargo for
`xtask`, `/usr/bin/timeout`, the matching MinGW `windres` and its preprocessor,
and `lld-link` discoverable on the builder's fixed
`/usr/local/bin:/usr/bin:/bin` tool path. The builder needs no Windows Rust
target libraries, Windows SDK, C compiler, or Wine. `--build-std` is rejected.
Both paths below are repository-relative:

```sh
cargo xtask dpnaddr-dll
# target/dpnaddr-runtime/dpnaddr.dll (x86_64-pc-windows-gnu, default)

cargo xtask dpnaddr-dll --target i686-pc-windows-gnu
# target/dpnaddr-runtime/i686/dpnaddr.dll
```

An explicit `--target x86_64-pc-windows-gnu` is also accepted. Each build uses a
fresh private `.dpnaddr-build-<pid>-<counter>` directory in its target lane for
the resource, normalized resource and linked DLL, then renames the staged DLL
into place and attempts to remove the stage on exit. Lane directory symlinks and
nonregular, symlinked or hard-linked output files are rejected; the destination
is checked again before rename. The builder clears the environment for windres
and lld-link, supplies the fixed tool path, `LC_ALL=C` and stage-local home,
temporary and XDG directories, and bounds each step to 60 seconds with a
five-second kill grace. This is controlled subprocess environment and staging,
not the live oracle's bubblewrap confinement.

On this checkout, the following setup keeps Cargo, temporary and home writes in
the repository and avoids downloads; it uses the already seeded Cargo cache and
installed host toolchain. If moved to another machine, adjust these absolute
paths and provide a seeded offline cache as needed.

```sh
mkdir -p target/dpnaddr-porting-check/home target/dpnaddr-porting-check/tmp target/dpnaddr-porting-check/xdg
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/local/bin:/usr/bin:/bin
export RUSTC=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc
export CARGO_HOME=/home/neo/dev/mustum/target/version-runtime-live-runner/cargo-home
export CARGO_TARGET_DIR=/home/neo/dev/mustum/target
export CARGO_NET_OFFLINE=true
export HOME=/home/neo/dev/mustum/target/dpnaddr-porting-check/home
export TMPDIR=/home/neo/dev/mustum/target/dpnaddr-porting-check/tmp
export TMP=/home/neo/dev/mustum/target/dpnaddr-porting-check/tmp
export TEMP=/home/neo/dev/mustum/target/dpnaddr-porting-check/tmp
export XDG_CACHE_HOME=/home/neo/dev/mustum/target/dpnaddr-porting-check/xdg
export XDG_CONFIG_HOME=/home/neo/dev/mustum/target/dpnaddr-porting-check/xdg
export XDG_DATA_HOME=/home/neo/dev/mustum/target/dpnaddr-porting-check/xdg
export XDG_STATE_HOME=/home/neo/dev/mustum/target/dpnaddr-porting-check/xdg
export RUSTUP_AUTO_INSTALL=0 RUSTUP_NO_UPDATE_CHECK=1
```

## Saved live evidence

| Architecture | Saved run under `target/dpnaddr-runtime-live-oracle/` | Target PE machine |
| --- | --- | --- |
| x64 | `1410789/` | `8664` |
| x86 | `1411140/` | `014c` |

For each reference and candidate, the main trace has **24 lines: 23 observation
rows plus one `complete` sentinel**, not 24 independent behavioral calls. The
rows are seven version values, one target-machine value, six
export/pointer/owner checks, six negative lookups, and three call-result rows.
Each of the separate cold-name and cold-ordinal traces has **10 lines**: a mode
label, eight data/check rows and a `complete` sentinel. Thus there are 44 trace
lines per side across the three probes, including three sentinels and two mode
labels.

All three probe statuses are zero on both sides of both runs. For each probe,
the `*-comparison.diff`, `*-builtin-expected.diff` and
`*-candidate-expected.diff` files are empty (nine per run). The saved candidate
snapshots match the current corresponding build outputs by SHA-256. Only CRLF
is normalized before traces are compared with each other and the embedded
expected traces.

The main C probe dynamically loads the DLL, checks version values, explicitly
loads `dpnet.dll`, looks up the export by name and ordinal, and compares both
addresses to `dpnet!DirectPlay8Create`. `GetModuleHandleEx` from the target
address verifies ownership by the loaded `dpnet` module. It checks five absent
names and ordinal 2. Calling all three pointers with an invalid GUID returns
`80004003` for a null output pointer and `80070057` for a non-null output
pointer, which remains unchanged. These are narrow error-path checks, not
successful address creation or exhaustive `dpnet` behavior.

The cold-name and cold-ordinal modes run in separate probe processes. Each
checks that `dpnet.dll` is absent both before and immediately after loading
`dpnaddr.dll`, then resolves the forward by name or ordinal 1 without explicitly
loading `dpnet`. `GetModuleHandleA` confirms that the target was autoloaded;
the probe checks its machine, the direct target export, pointer equality and
module ownership. Both modes match the expected results for both DLLs on both
architectures.

Native-module evidence is separate from those rows: the candidate probe uses
`WINEDLLOVERRIDES=dpnaddr=n;dpnet=b`, an absolute snapshot path and no native to
builtin fallback; each probe's stderr records that exact
`Z:\...\candidate\dpnaddr.dll` path. The reference lane uses `dpnaddr=b;dpnet=b` and reports
`C:\windows\system32\dpnaddr.dll` on x64 or
`C:\windows\syswow64\dpnaddr.dll` on x86. Both report the target as
`C:\windows\system32\dpnet.dll`; the probe checks its PE machine separately,
important because Wine's WoW64 loader reports `system32` for both. The probe
import audit rejects static `dpnaddr` and `dpnet` imports. Thus the path,
loader policy, address equality and owner check together establish that the
native candidate forwarded to the installed builtin target in these runs; they
do not establish forwarding to a ported target.

## Reproducing the isolated oracle

Build both candidates first. The live test is Linux-only and ignored by default;
it does not build or download candidates or source files. Place the exact pinned
`dpnaddr.spec` and `Makefile.in` under `target/wine/dlls/dpnaddr/` first; the
harness checks both before running. In addition to the build tools, it requires
exactly `/usr/bin/wine` reporting `wine-11.22`, wineserver, matching
MinGW GCC, headers and version import library, matching MinGW objdump,
`/usr/bin/timeout`, and `/usr/bin/bwrap` with usable user and network namespaces.
Both lanes create fresh `win64` prefixes; the x86 probe requires working Wine
WoW64 support. After the setup above:

```sh
MPF_DPNADDR_RUNTIME_LIVE=1 MPF_DPNADDR_RUNTIME_TARGET=x86_64-pc-windows-gnu cargo test --locked --offline -p mpf-dpnaddr-runtime --test live_runtime_oracle -- --ignored --exact native_forwarder_matches_wine --nocapture

MPF_DPNADDR_RUNTIME_LIVE=1 MPF_DPNADDR_RUNTIME_TARGET=i686-pc-windows-gnu cargo test --locked --offline -p mpf-dpnaddr-runtime --test live_runtime_oracle -- --ignored --exact native_forwarder_matches_wine --nocapture
```

`MPF_DPNADDR_RUNTIME_TARGET` defaults to x64; only the two target triples above
are accepted. Optional `MPF_WINESERVER`, `MPF_MINGW_GCC`, and
`MPF_MINGW_OBJDUMP` each name one executable, not arguments; defaults are
`/usr/bin/wineserver` and the architecture-matched
`/usr/bin/{x86_64,i686}-w64-mingw32-{gcc,objdump}`. Wine itself is fixed at
`/usr/bin/wine`, not selected through `PATH` or `MPF_WINE`.

Each invocation writes under `target/dpnaddr-runtime-live-oracle/<pid>/`, with
separate builtin and candidate sessions, prefixes, logs, statuses and diffs. The
harness clears subprocess environments, uses a read-only host filesystem in
bubblewrap with only the session work directory and its isolated `/tmp` and
`/dev/shm` writable, masks `/run`, drops capabilities and unshares user and
network namespaces. It bounds subprocesses and kills and waits for each session's
wineserver. The confinement assumes trusted tools and no adversarial concurrent
mutation of the repository. See `tests/live_runtime_oracle.rs` for the exact
commands and timeouts.

For a no-Wine audit of a built candidate, use the same test binary with
`--ignored --exact native_candidate_pe_is_data_only`, setting
`MPF_DPNADDR_RUNTIME_TARGET` for the desired architecture. Normal host tests use
synthetic PE fixtures and do not by themselves prove loader behavior.

## Limits

The saved evidence is specific to installed Wine **11.22**, the stated x86 and
x64 lanes, and the selected checks above. It does not prove behavior on native
Windows, other Wine versions, ARM, or every resource field and `dpnet` path.
The harness sets `WINEDEBUG=-all`; Wine debug-channel output and debug-build
variants are not compared. The resource has fixed non-debug file flags and a
`Wine 11.22` product string, so it is not a generic version resource for other
builds. The saved logs were inspected for this document; Wine was not rerun.
