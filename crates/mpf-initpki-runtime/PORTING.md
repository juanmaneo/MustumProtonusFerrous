# Native `initpki.dll` Phase 5 port

**Status: ported for Wine 11.22's complete source-defined x86 and x64 DLL contract.** This preserves the loader, export, stub, registration-wrapper, and native-preference behavior. It does not implement PKI or certificate APIs that the pinned DLL does not provide.

## Wine source oracle

The original Wine sources remain under `target/wine/`. `target/wine/VERSION` identifies the snapshot as Wine 11.22. The DLL-local source inventory is `dlls/initpki/Makefile.in` and `dlls/initpki/initpki.spec`; the native behavior also depends on shared `winecrt0` code. The builder and live test compare these originals byte-for-byte with the committed snapshots in `tests/data/` and verify the following SHA-256 pins:

| Wine source | SHA-256 |
| --- | --- |
| `dlls/initpki/Makefile.in` | `24ffcd31959593a03ceed5f71e337252d08710145168af681a5faf41ab150710` |
| `dlls/initpki/initpki.spec` | `646cf2e374e162112a64169c91130a92d39ce4a5852d8d2ce56e284771a86e34` |
| `libs/winecrt0/dll_main.c` | `19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9` |
| `libs/winecrt0/dll_register.c` | `4bf4ad9ab75389c90a7967b59bfecc9b680de3f8bfcd23b736ac81e29c130e4a` |
| `libs/winecrt0/register.c` | `25e671a69be803c1f144ebae644e4370f0784a68dd6eb51ba73117cc69169935` |
| `libs/winecrt0/stub.c` | `0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac` |

## Ported behavior

The spec defines four named exports at ordinals 1–4:

| Ordinal | Export | Wine behavior |
| ---: | --- | --- |
| 1 | `DllInstall` | Unknown-signature stub; repeatedly raises noncontinuable `EXCEPTION_WINE_STUB` (`0x80000100`) with two persistent string pointers: `initpki.dll` and `DllInstall`. |
| 2 | `DllRegisterServer` | Private stdcall registration wrapper; enumerates `WINE_REGISTRY` resources, then returns `S_OK`. |
| 3 | `DllUnregisterServer` | Private stdcall unregistration wrapper; enumerates `WINE_REGISTRY` resources, then returns `S_OK`. |
| 4 | `InitializePKI` | Unknown-signature stub with the same exception record, naming `InitializePKI`. |

The DLL has no resources, so the registration callback is not invoked and neither registration entry changes registry state. Wine's default `DllMain` returns `TRUE` and calls `DisableThreadLibraryCalls` only for process attach. `Makefile.in` sets `EXTRADLLFLAGS = -Wb,--prefer-native`; the native builder preserves the prefer-native PE characteristic.

The portable `mpf-initpki` crate models the export table, stub exception record, and resource-free registration results. `mpf-initpki-runtime` supplies the native ABI, shared-helper calls, and PE image for both architectures.

## Build

From the repository root:

```sh
cargo xtask initpki-dll
cargo xtask initpki-dll --target i686-pc-windows-gnu --build-std
```

Outputs are `target/initpki-runtime/initpki.dll` (x64) and `target/initpki-runtime/i686/initpki.dll` (i686). The builder verifies the pinned source inventory, links the Rust runtime, and validates the PE headers, entry point, exports/ordinals, imports, and prefer-native characteristic before installing the image.

## Runtime oracle evidence

The ignored Linux integration test runs the installed Wine 11.22 builtin and a freshly built native candidate in separate bounded bubblewrap environments. It checks exact module-path identity; each export by name and ordinal; both repeated stub exception payloads; each registration call's HRESULT, module and `WINE_REGISTRY` type; and `DllMain` behavior for entry reasons 0–4. The complete paired trace is 14 exact lines per architecture.

- x64 paired Wine builtin/native oracle: [`x64-oracle.log`](../../target/phase5-runner/x64-oracle.log).
- i686 paired Wine builtin/native oracle: [`x86-oracle-4.log`](../../target/phase5-runner/x86-oracle-4.log).
- Final focused portable/runtime/builder/workspace-package tests: [`initpki-final-tests.log`](../../target/phase5-runner/initpki-final-tests.log).
- The test's exact prerequisites, commands, source pins, and recorded runs are in [`tests/README.md`](tests/README.md).

This establishes parity with the installed Wine 11.22 DLL for the pinned source-defined contract. Native Windows execution and cryptographic/PKI functionality are not claimed.
