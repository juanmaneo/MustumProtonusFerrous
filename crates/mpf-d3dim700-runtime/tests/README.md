# `d3dim700.dll` Wine oracle

The ignored Linux integration test builds the candidate i686 DLL and compares
its live Wine 11.22 behavior with the installed builtin DLL. It validates all
18 name/ordinal exports, stub exception payloads and retries, module path, and
the version-resource size/content hash. `d3dim700.dll` is i386-only at this Wine
source pin.

## Prerequisites and source pins

- Linux with working unprivileged bubblewrap user namespaces and GNU `timeout`.
- `/usr/bin/wine` and `/usr/bin/wineserver`, both Wine 11.22.
- `/usr/bin/i686-w64-mingw32-gcc`, `i686-w64-mingw32-windres`, and GNU binutils.
- An installed direct Cargo binary, offline workspace dependencies, and Rust
  sources for the i686 `--build-std` candidate build.
- The Wine source checkout/snapshots under `target/wine/`; the test checks its
  pinned Makefile and spec before building.
- Installed reference `/usr/lib/wine/i386-windows/d3dim700.dll`, pinned by
  SHA-256 in `live_runtime_oracle.rs`.

The C probe compiles into a fresh directory under `target/`. The paired test
copies the pinned Wine inputs and offline Cargo cache into the nested build
sandbox. Every Wine process uses bounded bubblewrap; it fails closed if the
sandbox, source pin, reference image, or expected Wine version is unavailable.

## Run

From the repository root:

```sh
cargo test --locked --offline -p mpf-d3dim700-runtime
cargo xtask d3dim700-dll --target i686-pc-windows-gnu --build-std
```

The live tests are ignored by default. Set `MPF_CARGO` to an absolute path to
the direct installed `cargo` executable (not a rustup shim), then run:

```sh
MPF_CARGO=/absolute/path/to/cargo \
MPF_D3DIM700_RUNTIME_LIVE=1 \
MPF_D3DIM700_RUNTIME_BUILD_STD=1 \
cargo test --locked --offline -p mpf-d3dim700-runtime \
  --test live_runtime_oracle -- --ignored --exact native_d3dim700_matches_wine --nocapture
```

To establish only the installed builtin baseline, use the same command with
`builtin_baseline` instead of `native_d3dim700_matches_wine`; that mode does not
build the candidate. The paired test requires both live and build-std opt-ins.

## Recorded results

Results are retained under `target/phase5-runner/`:

- `d3dim700-live-baseline.log`: 1 builtin baseline passed.
- `d3dim700-live-paired4.log`: 1 fresh candidate/builtin paired run passed in
  30.46 seconds.
- `d3dim700-final-runtime.log`: 3 runtime unit tests and 2 sandbox tests passed;
  live tests were ignored for this non-opt-in run.
- `d3dim700-final-xtask.log`: all 4 focused builder/CLI tests passed.

The test compares observed Wine behavior, not guessed API signatures. It does
not exercise Direct3D functionality, x64 behavior, native Windows, or exhaustive
loader interactions.
