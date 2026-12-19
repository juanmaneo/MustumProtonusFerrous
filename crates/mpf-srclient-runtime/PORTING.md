# Native `srclient.dll` Phase 5 port

**Status: ported for Wine 11.22's complete source-defined x86/x64 DLL contract.**
The Wine spec declares 13 exports: eleven stubs and two forwarders to
`sfc_os.dll`. The shared `winecrt0` default entry disables thread notifications
on process attach and returns `TRUE`. This DLL adds no System Restore
implementation that Wine itself does not provide.

## Wine source oracle

The original Wine 11.22 tree remains under `target/wine/`. The builder and live
test compare source snapshots under `tests/data/` byte-for-byte against these
files, and the live test also pins their SHA-256 digests:

| Source | SHA-256 |
| --- | --- |
| `dlls/srclient/Makefile.in` | `40941db2f68f6e864c5a5371f7f93883f0cb31e304a3f8a74963b3be58b6e26a` |
| `dlls/srclient/srclient.spec` | `c1bdabef22f166cac1e3190157676c3825306ded616b25108d7c187ced5f565f` |
| `dlls/ntdll/exception.c` | `8482b84eb5cfb69ec0d574f8ca8448100a299dddd030f19b735cb2c0ac67ea8b` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `tools/winebuild/import.c` | `f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195` |
| `tools/winebuild/spec32.c` | `63cc882f997f09a4969ba3c0e149b69dcc98b4a79fae6b1e62ad098235b30e84` |

The runtime reproduces the generated stub's exception code (`0x80000100`),
noncontinuable flag, two exception parameters (`srclient.dll` and the export
name), and repeated raise loop. Ordinals 10 and 12 remain PE forwarders to
`sfc_os.SRSetRestorePointA` and `sfc_os.SRSetRestorePointW` respectively.

## Build

```sh
cargo xtask srclient-dll
cargo xtask srclient-dll --target i686-pc-windows-gnu --build-std
```

The x64 artifact is `target/srclient-runtime/srclient.dll`; i686 is
`target/srclient-runtime/i686/srclient.dll`. The builder checks the Wine source
pins, compiles a no-std Rust static library, links the exact ordinal/forwarder
map, and validates the resulting PE architecture, imports, and export set.
`--build-std` is an explicit offline i686 option and requires installed Rust
sources and MinGW tools.

## Runtime oracle

The opt-in test runs a C ABI probe under a bounded bubblewrap/Wine session. It
checks all 13 exports by name and ordinal, confirms both forwarded addresses
belong to `sfc_os.dll`, hooks `RaiseException` to compare two repeated records
from each of the eleven stubs, verifies the loaded DLL path, and invokes the
PE entry point for reasons 0–4 while observing `DisableThreadLibraryCalls`.
The installed Wine 11.22 `srclient.dll` and `sfc_os.dll` images are SHA-256
pinned for both x86 and x64. The candidate and builtin must produce identical
complete traces.

```sh
MPF_CARGO=/absolute/path/to/direct/cargo \
MPF_SRCLIENT_RUNTIME_LIVE=1 \
cargo test --locked --offline -p mpf-srclient-runtime \
  --test live_runtime_oracle -- --ignored --exact native_srclient_matches_wine_builtin --nocapture
```

For i686, also set `MPF_SRCLIENT_RUNTIME_TARGET=i686-pc-windows-gnu` and
`MPF_SRCLIENT_RUNTIME_BUILD_STD=1`. A separate `builtin_baseline` ignored test
checks the installed reference without rebuilding the candidate. The paired
x64 and i686 runs passed; see [`srclient-live-x64.log`](../../target/phase5-runner/srclient-live-x64.log)
and [`srclient-live-x86.log`](../../target/phase5-runner/srclient-live-x86.log).
This proves parity with Wine 11.22 on the tested architectures, not behavior on
native Windows or functionality absent from Wine's implementation.
