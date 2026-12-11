# Reference sources

| Repo | URL | Pinned at | Notes |
|------|-----|-----------|-------|
| Wine | https://gitlab.winehq.org/wine/wine | tag `wine-11.22` (9f8c4ae) | main port target |
| Valve Proton | https://github.com/ValveSoftware/Proton | HEAD 1f089f5 | "Proton flavour": patches, dxvk/vkd3d-proton submodules, `proton` script |
| DXVK | https://github.com/doitsujin/dxvk | HEAD 71bf4ba | D3D8/9/10/11 -> Vulkan |
| vkd3d-proton | https://github.com/HansKristian-Work/vkd3d-proton | HEAD 5b1089c | D3D12 -> Vulkan |
| umu-launcher | https://github.com/Open-Wine-Components/umu-launcher | HEAD e2b203a | Python launcher for games/tools in a UMU prefix |

Release pages: https://gitlab.winehq.org/wine/wine/-/releases/wine-11.22
(mirror: https://www.winehq.org/)

## Disk-light source comparison

Local checkouts under `../repos` are optional for source-level work and may have
been removed to reclaim disk space. Do not restore a checkout or download a full
archive merely to inspect a function. Read individual files at the pinned tag,
for example:

`https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/ntdll/path.c`

Keep exact source references with the port and distinguish implementation-derived
regressions from tests actually run against a Wine binary. FreeDOS and DOSBox may
provide useful DOS background, but their shell search, extension, and emulation
policies do not override the pinned Wine/Proton compatibility contract.

The `xtask compare` commands still require their local reference trees. Live-oracle
tests still require the artifacts named by each test; remote source inspection is
not a substitute for those gates and does not establish drop-in compatibility.

## Live conformance oracle configuration

`cargo run -p mpf-conformance` runs seeded Rust cases only; its success is not a
live Wine comparison. To request a live comparison explicitly:

```sh
MPF_CONTAINER_RUNTIME=/usr/bin/podman \
MPF_WINE_ORACLE_IMAGE=mpf-wine-oracle:bookworm \
cargo run -p mpf-conformance -- --oracle shlwapi
```

- `MPF_CONTAINER_RUNTIME` selects one Docker/Podman-compatible executable name or
  path (default `docker`). It is not shell text: do not include flags or a command
  prefix in the value. Paths, including spaces and native non-UTF-8 path bytes,
  are passed directly to process creation.
- `MPF_WINE_ORACLE_IMAGE` selects an already provisioned local image (default
  `mpf-wine-oracle:bookworm`). Native bytes are preserved rather than silently
  replaced by the default; the runtime must reject invalid image references.
  The invocation is
  `<runtime> run --rm --pull=never --network none -- <image> <dll>`: neither a
  missing image nor the probe can trigger an automatic image pull through this
  command. The `--` prevents an image override from becoming another runtime
  option.
- Defaults apply only to unset variables. Empty overrides fail an explicitly
  requested oracle check. Child-process callers and integration tests can use
  `Command::env` / `Command::env_remove` without mutating the parent environment.
- The image must run the selected probe against real Wine and emit
  `oracle_version=<Wine version>` with a non-blank version as its first stdout
  line, followed by that probe's observation lines. Stdout must be valid UTF-8;
  malformed bytes are not accepted through lossy decoding. A generic Wine image,
  source files, or a runner that merely echoes the Rust expectations is not a
  live differential oracle.

Missing executables/images, failed runs, missing/blank version headers, invalid
UTF-8 output, and observation mismatches return exit code 1, not success or a
skipped test. Unknown probes and invalid CLI syntax return 2. Diagnostics identify
the command, preserve the OS
launch error or child status, and show captured stdout/stderr for failed runs.
CLI transport/configuration regressions are not evidence of live Wine agreement.

The `oracle/wine` build context referenced by older comparison instructions is
absent from this checkout. Provision a trusted probe-enabled image externally and
select it explicitly; do not treat that unavailable build command as a working
setup procedure. The separate `target/oracle` tree (Wine runner, DLLs, probes, and
prefix) required by crate-specific live tests is also absent here. Selecting a
conformance container image does not configure or satisfy those separate tests.
Do not download a full checkout merely to bypass these missing-artifact blockers.

## wine-11.22 highlights (from `ANNOUNCE.md` at the tag)

- Locale data updated to Unicode CLDR 49
- AVX support in x86 emulation on ARM64
- Address space randomization
- Improved glyph metrics in Tahoma font
- DTD validation reimplemented in MSXML
- 34 bugs fixed (Tahoma Bold, Guild Wars 2, Overwatch 2 SAPI, ...)

## Proton notes

Proton carries Wine patches on top of upstream plus git submodules for dxvk,
vkd3d-proton, dxvk-nvapi, ffmpeg, gstreamer, etc., and the `proton` python
script that drives prefix setup and env (DXVK_*, PROTON_*, WINEESYNC...). The
MPF Phase 4 target is a Rust equivalent of that script plus a Rust umu port.
