# Wine `hrtfapo.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/hrtfapo/{main.c,hrtfapo.spec,Makefile.in}` and Wine's shared
`__wine_spec_unimplemented_stub` implementation.

## Coverage

- The complete five-export spec table and automatic ordinals.
- `CreateHrtfApo`: Wine checks no parameters and unconditionally returns
  `E_NOTIMPL`; the model preserves that result and does not modify its output
  argument. Diagnostic `FIXME` logging is omitted.
- The four `@ stub` exports: exact `EXCEPTION_WINE_STUB` code,
  `EXCEPTION_NONCONTINUABLE` flag, two parameters, `hrtfapo.dll` module name, and
  per-export function name.
- Module metadata from `Makefile.in`.

The Rust stub APIs return a record model instead of raising a noncontinuable
process exception. COM interface and input-structure details are not needed by the
only implemented C function, whose body ignores both pointers.

## Oracle and tests

`cargo test -p mpf-hrtfapo` checks source-derived behavior and all exports against
Wine 11.22 `winebuild` and a bounded live i386 probe. The probe calls
`CreateHrtfApo` with varied pointer inputs, resolves the other exports by name and
ordinal, and captures every stub exception. Probe artifacts and Wine state remain
under `target/hrtfapo-live-oracle/`.
