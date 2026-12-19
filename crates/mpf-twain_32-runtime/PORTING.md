# Native `twain_32.dll` Phase 5 port

**Status: ported for Wine 11.22's complete i386 source-defined DLL contract.** The image is a data-only, no-entry-point PE with one export forwarder and no code, imports, or resources. The TWAIN Source Manager implementation remains in `twaindsm.dll`, exactly as Wine's source specifies.

## Wine source oracle

The original Wine sources remain under `target/wine/`; `target/wine/VERSION` pins the snapshot to Wine 11.22. The builder verifies that these two files match the committed source snapshots in `tests/data/` byte-for-byte:

| Wine source | SHA-256 |
| --- | --- |
| `dlls/twain_32/Makefile.in` | `089d3c9774eb58102fb4b82396da6f3f887546513c6efd7a7409a2713215590f` |
| `dlls/twain_32/twain_32.spec` | `52974485a3ea8668d5a15589d6264bae5528f61488bce89b409954348f69c342` |

`Makefile.in` selects i386 only and sets `-Wb,--data-only`. The spec declares `@ stdcall DSM_Entry(ptr ptr long long long ptr) twaindsm.DSM_Entry`. The native image exports that forwarder as ordinal 1; it deliberately contains no Rust function body.

## Build

From the repository root:

```sh
cargo xtask twain_32-dll
cargo xtask twain_32-dll --target i686-pc-windows-gnu
```

Both commands build `target/twain_32-runtime/i686/twain_32.dll`. The builder audits the Wine source snapshot, uses the i386 GNU assembler and `lld-link`, validates the PE32 data-only headers/checksum, and requires exactly the named/ordinal-1 `DSM_Entry` forwarder to `twaindsm.DSM_Entry`. x64 and `--build-std` are rejected because the Wine Makefile does not build this module for those targets and the DLL has no Rust code.

## Runtime oracle

The ignored Linux integration test runs a small i386 probe twice against installed Wine 11.22: once with the builtin DLL forced and once with the freshly built native DLL placed beside the probe. It verifies that name and ordinal lookups resolve to the same `twaindsm!DSM_Entry` pointer, that an unknown export remains absent, and that the native wrapper was loaded from the candidate path. The installed `twain_32.dll` and `twaindsm.dll` are SHA-256 pinned in the test.

```sh
MPF_TWAIN_32_RUNTIME_LIVE=1 cargo test -p mpf-twain_32-runtime --test live_runtime_oracle -- --ignored --nocapture
```

The paired Wine 11.22 run passed; its trace is in [`twain32-live5.log`](../../target/phase5-runner/twain32-live5.log). This establishes parity for the source-defined forwarder on Wine 11.22 i386. It does not port or claim additional TWAIN Source Manager behavior beyond the independently mapped `twaindsm.dll`.
