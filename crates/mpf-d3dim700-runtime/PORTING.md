# Native `d3dim700.dll` porting notes

**Status: ported for Wine's complete i386 source-defined DLL contract.** This is a
stub-compatible DLL, not an implementation of Direct3D 7. The Wine 11.22
`dlls/d3dim700/Makefile.in` enables only `i386`; no x64 implementation is
claimed.

## Pinned source and behavior

Reference: Wine 11.22, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
The original files are kept under `target/wine/dlls/d3dim700/` as requested.
Their SHA-256 values are:

| File | SHA-256 |
| --- | --- |
| `Makefile.in` | `64aa0bba3e5b0a4ad566b973ebb9924828d5a92104111c1539efc8fe6112ba76` |
| `d3dim700.spec` | `fcdf3d2f7a1b990c41a72c13db982df1541d1628ce95c62348fc4a4c6f19e1ad` |

The pinned spec defines 18 named, unknown-signature `@ stub` exports at
ordinals 1–18 in source order. Wine's shared
`libs/winecrt0/stub.c::__wine_spec_unimplemented_stub` repeatedly raises
`EXCEPTION_WINE_STUB` (`0x80000100`), noncontinuable, with two persistent
pointers to `d3dim700.dll` and the public export name. The Rust native DLL
preserves that behavior and does not invent signatures, return values, or
argument cleanup. Its entry returns `TRUE` and calls
`DisableThreadLibraryCalls` on process attach. The default version resource
matches Wine's source defaults. The portable `mpf-d3dim700` crate is not linked
into this native runtime.

## Build and oracle

Build the i686 PE from the repository root with the installed Windows GNU
compiler tools and Rust sources available to `--build-std`:

```sh
cargo xtask d3dim700-dll --target i686-pc-windows-gnu --build-std
```

Output: `target/d3dim700-runtime/i686/d3dim700.dll`.
The builder verifies the checked-in source snapshots against `target/wine/`,
then validates the linked PE, exports, imports, entry, and version resource
before installing the output.

The ignored Linux integration tests compare against the installed Wine 11.22
i386 builtin DLL at `/usr/lib/wine/i386-windows/d3dim700.dll` (SHA-256
`e600339886392730824c001506834a9a43d178f417573930ccf61c86b083ba2e`). They
check module-path identity, every export by name and ordinal, exact exception
code/flags/count/payload and repeated exception calls, and the version-resource
size/content hash. The native test builds a fresh candidate and requires its
full normalized runtime trace to equal the builtin trace. Wine runs in the
mandatory bounded bubblewrap sandbox; logs and temporary data remain under
`target/`.

The test's exact commands, prerequisites, and recorded results are in
[`tests/README.md`](tests/README.md). Successful recorded runs:

- [`d3dim700-live-baseline.log`](../../target/phase5-runner/d3dim700-live-baseline.log):
  installed builtin baseline passed.
- [`d3dim700-live-paired4.log`](../../target/phase5-runner/d3dim700-live-paired4.log):
  fresh native/builtin comparison passed (30.46 s).
- [`d3dim700-final-runtime.log`](../../target/phase5-runner/d3dim700-final-runtime.log):
  3 runtime unit tests and 2 sandbox tests passed; 2 live-only cases ignored in
  this non-opt-in run.
- [`d3dim700-final-xtask.log`](../../target/phase5-runner/d3dim700-final-xtask.log):
  all 4 focused builder/CLI tests passed.

This is runtime parity for the complete Wine 11.22 i386 stub DLL contract and
its version resource. It does not claim Direct3D functionality, x64 support,
native-Windows testing, or exhaustive system-loader behavior.
