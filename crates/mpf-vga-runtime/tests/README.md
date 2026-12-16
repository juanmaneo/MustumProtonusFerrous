# `vga` native image oracle

The Linux integration test compares freshly built x86/x64 native images against
Wine 11.22, with independently specified traces before builtin/native comparison.
See [PORTING.md](../PORTING.md) for the source contract, hashes, recorded results
and limits. `vga.dll` has no executable code; this is a native-subsystem resource
image with its PE DLL bit clear, not a graphics driver.

## Prerequisites

- Working unprivileged bubblewrap user/network namespaces and GNU `timeout`.
- `/usr/bin/wine` and `/usr/bin/wineserver`, version 11.22, with new-WoW64 support.
- Matching x64/x86 MinGW GCC, objdump and windres, plus `lld-link`.
- Direct installed Rust/Cargo binaries and the locked offline Cargo dependencies
  in `target/version-runtime-live-runner/cargo-home`.
- Five pinned source files listed in `PORTING.md`, individually cached under
  `target/wine/`. No full Wine checkout or downloaded oracle DLL is needed.

The installed reference images are
`/usr/lib/wine/x86_64-windows/vga.dll` and
`/usr/lib/wine/i386-windows/vga.dll`. Each prefix copy must match its installed
image byte-for-byte and carry Wine's builtin marker; the freshly built candidate
must not carry that marker. Build failure, missing fixtures, unexpected output
or unavailable confinement fail explicitly rather than skip or fall back.

## Run

From the repository root, configure direct installed compiler paths and put all
Cargo state, home and temporary files under `target/`. Example for this host:

```sh
mkdir -p target/vga-validation/home target/vga-validation/tmp target/vga-validation/xdg
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/local/bin:/usr/bin:/bin
export HOME="$PWD/target/vga-validation/home"
export TMPDIR="$PWD/target/vga-validation/tmp"
export TMP="$TMPDIR" TEMP="$TMPDIR"
export XDG_CONFIG_HOME="$PWD/target/vga-validation/xdg"
export XDG_CACHE_HOME="$XDG_CONFIG_HOME" XDG_DATA_HOME="$XDG_CONFIG_HOME"
export XDG_STATE_HOME="$XDG_CONFIG_HOME" XDG_RUNTIME_DIR="$XDG_CONFIG_HOME"
export CARGO_HOME="$PWD/target/version-runtime-live-runner/cargo-home" CARGO_TARGET_DIR="$PWD/target"
export MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo

# Host unit/validator tests; live tests are opt-in.
cargo test --locked --offline -p mpf-vga-runtime

# Build fresh output, compare independently checked builtin/native lanes.
MPF_VGA_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-vga-runtime --test live_runtime_oracle -- --ignored --exact paired::native_vga_matches_wine --nocapture
MPF_VGA_RUNTIME_LIVE=1 MPF_VGA_RUNTIME_TARGET=i686-pc-windows-gnu cargo test --locked --offline -p mpf-vga-runtime --test live_runtime_oracle -- --ignored --exact paired::native_vga_matches_wine --nocapture
```

`MPF_VGA_RUNTIME_TARGET` defaults to `x86_64-pc-windows-gnu`. Any
`MPF_VGA_RUNTIME_BUILD_STD` setting is rejected: no Windows Rust libraries or
compiled module code are required. `MPF_CARGO` must be a direct installed binary,
not a rustup shim. The two other opt-in modes establish the installed builtin
baseline and audit already existing candidate PEs; neither alone proves freshly
built candidate parity.

## Isolation and evidence

Every build/probe/Wine/cleanup subprocess is foreground and timeout-bounded,
with cleared environment and mandatory bubblewrap. Only repository `target/`
is writable; `/tmp` and `/dev/shm` are target-backed, `/run` is masked, devices
are minimal and networking isolated. Wine commands disallow nested user
namespaces. Only the build-specific wrapper permits nesting so the builder can
apply its own mandatory sandbox; there is no unconfined fallback.

Each side has an isolated win64 prefix. Both bounded `wineserver -k` and `-w`
are attempted on success, failure and unwinding, including when shutdown log
creation fails. Artifact failures still fail the test. Host mock regressions
verify shutdown actually executes despite logging failure without starting Wine.

Artifacts under `target/vga-runtime-live-oracle/` retain commands, statuses,
source pins, builds, PE audits, image snapshots, raw/expected traces, exact
comparison diffs and cleanup records. The recorded final validation archived
its artifacts under `target/vga-final-validation-20261216/`; its `summary.json`
indexes both successful paired architectures and controls. Full version-resource
bytes are checked, not only selected version strings. Missing/altered resources,
wrong repeat/reload handles and unexpected output cannot satisfy the positive
trace merely by matching between two wrong lanes.

Line endings in C traces are normalized from CRLF to LF. Variable loader paths
are checked against the requested files before being omitted from the portable
comparison; fixed values and complete resource bytes are not learned from the
candidate. Tests do not claim exhaustive Win32 API fuzzing, hostile concurrent
workspace security, native Windows execution or global coverage-gate completion.
