# `security` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`, revision `9f8c4ae`). `dlls/security` contains `security.spec` and `Makefile.in`; there are no C implementation sources.

## Ported surface

- All 36 named stdcall forwarders in `security.spec`, including exact names, ordinals, parameter counts, and `secur32` targets.
- Exact-name and ordinal lookup, plus forwarding-string split behavior.
- PE-verified alias names and ordinal resolution metadata; these are inert descriptions and do not load or invoke `secur32`.
- `MODULE = security.dll`, `IMPORTS = secur32`, `EXTRADLLFLAGS = -Wl,-noentry`, and the spec-only source list.
- `winebuild --def` output for i386, x86_64, ARM, and AArch64; live i386 name/ordinal resolution and x86_64 PE forwarder identity.

## Runtime scope

The DLL contains no implementation bodies: its behavior is to forward all 36 APIs to `secur32`. The Rust port records the loader-facing forwarder metadata and leaves the actual API behavior to the `secur32` implementation. The spec contains no stubs.

## Validation

- `cargo test -p mpf-security`
- `cargo clippy -p mpf-security --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

Package tests compare the pinned Wine spec/Makefile, four architecture-specific `winebuild` definitions, PE alias data, and live Wine 11.22 i386 exports and x86_64 forwarder identities.
