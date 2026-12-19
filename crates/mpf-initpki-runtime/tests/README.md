# `initpki.dll` Wine 11.22 runtime oracle

`live_runtime_oracle.rs` contains two opt-in tests: `builtin_baseline` verifies the installed builtin DLL, and `native_initpki_matches_wine` requires the builtin and a fresh Rust-built DLL to produce the same complete runtime trace. Both architectures are covered. The trace exercises all four exports by name and ordinal, the two repeated unimplemented-stub exception records, both shared registration wrappers, and `DllMain` for entry reasons 0–4.

## Prerequisites

- Linux with `/usr/bin/wine` and `/usr/bin/wineserver` at Wine 11.22.
- Working unprivileged bubblewrap namespaces and GNU `timeout`.
- `/usr/bin/x86_64-w64-mingw32-gcc` and `/usr/bin/i686-w64-mingw32-gcc`.
- A direct installed Cargo executable and an offline workspace dependency cache. The paired test's `MPF_CARGO` must be an absolute direct Cargo binary path, not a rustup shim.
- For i686, installed Rust source components for offline `--build-std` (`core`/`compiler_builtins`) and the i686 MinGW compiler.
- `target/wine/` plus the pinned snapshots under `tests/data/`. The test checks the original Wine 11.22 source hashes and requires the installed builtin images to match their pinned hashes:
  - x64 `/usr/lib/wine/x86_64-windows/initpki.dll`: `f31602cc01694ec5dcba6b1fc2ce6a1a397b89dff2052df0ab4964da11748593`.
  - i386 `/usr/lib/wine/i386-windows/initpki.dll`: `0fd10782204f2555b0fa331aac4d544877c163b34bc6a198a673516094b0ee93`.

The C probe and every Wine prefix, process log, build copy, and test artifact remain under `target/`. Wine runs use the mandatory bounded bubblewrap sandbox and fail closed if the sandbox, source pins, installed image, or Wine version differ.

## Run the builtin baseline

The baseline does not build a Rust candidate. Set `MPF_INITPKI_RUNTIME_TARGET` for the desired architecture; it defaults to x64. i686 requires the explicit `MPF_INITPKI_RUNTIME_BUILD_STD=1` opt-in even for the baseline.

```sh
MPF_INITPKI_RUNTIME_LIVE=1 \
MPF_INITPKI_RUNTIME_TARGET=x86_64-pc-windows-gnu \
cargo test --locked --offline -p mpf-initpki-runtime --test live_runtime_oracle -- \
  --ignored --exact builtin_baseline --nocapture
```

For the i686 baseline, set `MPF_INITPKI_RUNTIME_TARGET=i686-pc-windows-gnu` and `MPF_INITPKI_RUNTIME_BUILD_STD=1` instead.

## Build and run the paired oracle

The native candidate is built offline by the test through `cargo xtask initpki-dll`. `MPF_CARGO` must point to the direct installed Cargo binary used for that nested build.

```sh
MPF_CARGO=/absolute/path/to/direct/cargo \
MPF_INITPKI_RUNTIME_LIVE=1 \
MPF_INITPKI_RUNTIME_TARGET=x86_64-pc-windows-gnu \
cargo test --locked --offline -p mpf-initpki-runtime --test live_runtime_oracle -- \
  --ignored --exact native_initpki_matches_wine --nocapture
```

For i686, use:

```sh
MPF_CARGO=/absolute/path/to/direct/cargo \
MPF_INITPKI_RUNTIME_LIVE=1 \
MPF_INITPKI_RUNTIME_TARGET=i686-pc-windows-gnu \
MPF_INITPKI_RUNTIME_BUILD_STD=1 \
cargo test --locked --offline -p mpf-initpki-runtime --test live_runtime_oracle -- \
  --ignored --exact native_initpki_matches_wine --nocapture
```

The candidate builder compiles i686 `core` offline; it does not download toolchains or dependencies. The installed Wine DLL remains the behavioral oracle, and the test requires exact equality between the builtin and native 14-line traces.

## Recorded results

- [`x64-oracle.log`](../../../target/phase5-runner/x64-oracle.log): paired x64 test passed; builtin and native traces matched.
- [`x86-oracle-4.log`](../../../target/phase5-runner/x86-oracle-4.log): paired i686 test passed; builtin and native traces matched.

The oracle confirms the pinned loader/export/stub/registration contract, not native Windows execution or PKI functionality.
