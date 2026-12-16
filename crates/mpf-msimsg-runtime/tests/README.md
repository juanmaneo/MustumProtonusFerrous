# Native msimsg oracle

The Linux harness builds fresh x86/x64 resource DLLs and compares them with
installed Wine 11.22. Every side must first satisfy independent PE, payload,
loader and resource-API expectations. See [PORTING.md](../PORTING.md) for source
pins, encoding provenance and recorded limits.

## Requirements and setup

Requires working bubblewrap user/network namespaces, GNU `timeout`, Wine 11.22
at `/usr/bin/wine` and `/usr/bin/wineserver`, new-WoW64, both MinGW GCC/objdump/
windres architectures, `lld-link`, direct installed stable Rust/Cargo binaries,
and the locked offline Cargo dependencies. Cache the seven pinned Wine source
files listed in `PORTING.md` under `target/wine/`; no full checkout is required.

Run from the repository root with all writable state under `target/`. Example
using this host's direct compiler paths:

```sh
mkdir -p target/msimsg-validation/home target/msimsg-validation/tmp target/msimsg-validation/xdg
export PATH=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:/usr/local/bin:/usr/bin:/bin
export HOME="$PWD/target/msimsg-validation/home"
export TMPDIR="$PWD/target/msimsg-validation/tmp"
export TMP="$TMPDIR" TEMP="$TMPDIR"
export XDG_CONFIG_HOME="$PWD/target/msimsg-validation/xdg"
export XDG_CACHE_HOME="$XDG_CONFIG_HOME" XDG_DATA_HOME="$XDG_CONFIG_HOME"
export XDG_STATE_HOME="$XDG_CONFIG_HOME" XDG_RUNTIME_DIR="$XDG_CONFIG_HOME"
export CARGO_HOME="$PWD/target/version-runtime-live-runner/cargo-home" CARGO_TARGET_DIR="$PWD/target"
export MPF_CARGO=/home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo

cargo test --locked --offline -p mpf-msimsg -p mpf-msimsg-runtime
MPF_MSIMSG_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-msimsg-runtime --test live_runtime_oracle -- --ignored --exact paired::native_msimsg_matches_wine --nocapture
MPF_MSIMSG_RUNTIME_LIVE=1 MPF_MSIMSG_RUNTIME_TARGET=i686-pc-windows-gnu cargo test --locked --offline -p mpf-msimsg-runtime --test live_runtime_oracle -- --ignored --exact paired::native_msimsg_matches_wine --nocapture
```

The architecture defaults to `x86_64-pc-windows-gnu`.
`MPF_MSIMSG_RUNTIME_BUILD_STD` is rejected: there is no executable module code
or Windows Rust library to rebuild. `MPF_CARGO` must name a direct installed
stable binary, not a rustup shim. Separate opt-in baseline/static checks do not
substitute for the paired fresh-build test.

## Assertions and isolation

The sole resource is `RT_RCDATA / 1703 / 0x0409`, **268 UTF-16LE bytes**, ending
in two NUL WORDs and retaining `[2]`. The positive oracle never accepts the old
134-byte ANSI encoding or adds a version resource. The candidate is an ordinary
no-entry DLL with CUI subsystem 6.0/OS 4.0, not VGA's native-subsystem image.
Installed references may have a nonzero but empty import directory; no imported
DLLs are allowed on either side.

Normal and datafile lifecycles verify every first, repeat, retained and reloaded
handle. Resource enumeration/API observations, absent exports/version info,
full payload bytes and exact recorded return/error values are required before
builtin/native comparison. Missing/altered/localized resources and deliberate
wrong-handle substitutions must fail the positive assertions for the intended
reason. Host tests reject payload, truncation, header, import and trace mutations.
C trace CRLF is normalized to LF; requested paths are independently verified,
not merely stripped to allow arbitrary modules.

The harness reuses VGA's bounded bubblewrap and cleanup implementation through
explicit named-module/work-directory APIs. Wine runs disallow nested user
namespaces; only the builder launcher permits its own nested mandatory sandbox.
Child environments are cleared. The host/repository are read-only except
`target/`; home/tmp/shm are target-backed, `/run` is masked, devices minimal and
networking private. Both bounded kill and wait are attempted on success or
failure, including when logging fails. No unconfined or stale-output fallback
exists. This assumes trusted tools and no hostile concurrent path replacement.

New artifacts are retained under `target/msimsg-runtime-live-oracle/`. Final
recorded invocations, counter/hash and mount/environment audits are indexed in
`target/msimsg-post-review-validation-20261216/`. Its `exact-commands.sh` preserves
complete cleared-environment, timeout-bounded reproduction commands. These tests
are not native-Windows validation, exhaustive Win32 fuzzing or a passing global
coverage gate.
