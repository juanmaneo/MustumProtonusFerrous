# `softpub` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`, revision `9f8c4ae`). The implementation is in `src/` and live comparison is in `tests/live_oracle.rs`.

## Ported surface

- Complete 24-entry `dlls/softpub/softpub.spec` export table, including names, ordinals, calling conventions, parameter lists, and export kinds.
- `dlls/softpub/Makefile.in` module/import/source metadata.
- i386 stdcall stack-byte accounting and `winebuild --def` output for i386, x86_64, ARM, and AArch64.
- Exact forwarding targets for all 21 exports forwarded to `wintrust`.
- Three `@ stub` exports and their Wine unimplemented-stub exception record, including the Wine stub and noncontinuable exception codes.

## Runtime scope

Wine's `softpub` directory has no C implementation sources. Its 21 forwarded APIs are implemented by `wintrust`; this crate records their forwarding identity rather than duplicating that DLL's behavior. The remaining three exports are intentionally stubs, matching Wine's unimplemented-stub exception record. The Rust helpers return the exception record instead of reproducing Wine's non-returning loop. All exports resolve in the live i386 Wine oracle by name and ordinal, and the forwarders match the live `wintrust` target.

## Validation

- `cargo test -p mpf-softpub`
- `cargo clippy -p mpf-softpub --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

The package tests compare metadata and generated export definitions against the pinned Wine source/build tools; the live-oracle test checks exports and forwarding against the Wine 11.22 build/runtime.
