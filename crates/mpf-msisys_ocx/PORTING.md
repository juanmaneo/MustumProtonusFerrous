# `msisys.ocx` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`). The Rust behavior model is in `src/`; the live comparison is in `tests/live_oracle.rs`.

## Ported surface

- All four entries from `dlls/msisys.ocx/msisys.ocx.spec`, including ordinals and private visibility.
- `DllGetClassObject` always returns `CLASS_E_CLASSNOTAVAILABLE` and leaves the output pointer unchanged, including null and non-null argument combinations.
- Generated/default `DllCanUnloadNow`, `DllRegisterServer`, and `DllUnregisterServer` results (`S_FALSE`, `S_OK`, and `S_OK`) compared with the live i386 DLL.
- `MODULE`, `IMPORTS`, and `SOURCES` from `dlls/msisys.ocx/Makefile.in`.
- `winebuild --def` output and successful live name/ordinal resolution for all four exports.

## Remaining difference

Wine's `DllGetClassObject` emits a `FIXME` debug trace. The Rust model does not emit Wine-compatible debug-channel output; the trace does not affect the function's return value or pointer behavior. There are no `@ stub` exports.

## Validation

- `cargo test -p mpf-msisys_ocx`
- `cargo clippy -p mpf-msisys_ocx --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

The live test uses the pinned Wine 11.22 source, `winebuild`, and i386 Wine runtime. It loads the actual DLL, probes all four exports by name and ordinal, and compares the callable HRESULT results.
