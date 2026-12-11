> **⚠️ Work in progress.** MPF is in early development and cannot run Windows applications yet. Phases 0–4 are done: the PE loader, a subset of ntdll, kernel32 and advapi32, headless user32 and gdi32, the dxvk/vkd3d configuration layer, and Rust versions of Proton's `proton` script and umu-launcher (`mpf-proton`, `mpf-umu`). Phase 5 is in progress: 747 of the 747 `dlls/` components have a port crate (723 partial, 24 fully ported), none remain native, and none are unported (see `coverage/mapping.txt`). APIs, crate layout, and behavior will change without notice. Do not use it for anything that needs to work.

# Mustum Protonus Ferrous (MPF)

The full name is a joke. **Mustum** is Latin for young wine (must), so the project is the younger Wine. **Protonus** gives it a Latin ending to match Valve's Proton, the flavour it follows. **Ferrous** (iron) is for the Rust implementation. In short, the project is just called Mustum, since it is the younger Wine.

A Rust port of Wine (Proton flavour), built incrementally, one component at a time.

The `mpf-ntdll::rbtree` module provides a safe arena-backed port of Wine's caller-positioned `RtlRbInsertNodeEx` and `RtlRbRemoveNode` operations. It preserves node handles while replacing intrusive raw-pointer links with tree-bound IDs. The `mpf-ntdll::splay` module provides the corresponding safe arena API for `RtlSubtreePredecessor`, `RtlSubtreeSuccessor`, `RtlRealPredecessor`, `RtlRealSuccessor`, `RtlSplay`, `RtlDeleteNoSplay`, and `RtlDelete`. The `mpf-ntdll::acl` module provides safe Rust models of `RtlAddAce`, `RtlAddAccessAllowedAce`, `RtlAddAccessAllowedAceEx`, `RtlAddAccessDeniedAce`, `RtlAddAccessDeniedAceEx`, `RtlAddAuditAccessAce`, `RtlAddAuditAccessAceEx`, `RtlAddMandatoryAce`, `RtlAddProcessTrustLabelAce`, `RtlQueryInformationAcl`, `RtlCreateAcl`, `RtlDefaultNpAcl`, `RtlDeleteAce`, `RtlGetAce`, `RtlValidAcl`, and `RtlFirstFreeAce`, preserving Wine's status/result behavior and avoiding out-of-bounds reads and writes in slice-based APIs. It also preserves Wine's unconditional `STATUS_NOT_IMPLEMENTED` stubs for `RtlAddAccessAllowedObjectAce`, `RtlAddAccessDeniedObjectAce`, `RtlAddAuditAccessObjectAce`, and `RtlSetInformationAcl`. The `mpf-ntdll::sid` module provides safe SID byte helpers and an owned-output model of `RtlAllocateAndInitializeSid`.

- [ROADMAP.md](ROADMAP.md): phases and current progress
- [ARCHITECTURE.md](ARCHITECTURE.md): mapping from Wine/Proton components to MPF crates
- [COMPARE.md](COMPARE.md): comparing the port against reference sources
- [SOURCES.md](SOURCES.md): pinned reference revisions

## ntdll runtime models

`mpf_ntdll::runtime::Runtime` is a shared, blocking **in-process** synchronization
API over event, semaphore and mutant models. Clones share one handle table,
object store and wait queue; duplicate handles refer to the same live object with
equal or reduced rights. A host mutex serializes state changes and atomic
wait-all acquisition, while a condition variable parks host threads without
polling. Wait-any preserves the first original index of aliases; wait-all rejects
duplicate object identities. Waits support finite relative monotonic timeouts or
infinite blocking, and registered waits retain objects after handle closure.
Handles are runtime-scoped tokens, not NT ABI handles; there is no wineserver or
cross-process support, APC/alertable waits, or automatic mutant abandonment on
host thread exit (abandonment is explicit).

`mpf_ntdll::thread::Thread` separately models suspend counts, not host scheduling.
`CREATE_SUSPENDED` initializes the count to one; `suspend()` increments it and
returns the previous count, rejecting counts at or above 127. Suspending a
terminated model returns access denied before checking that limit. `resume()`
returns the previous count and decrements only when nonzero, even for terminated
models. Supplied snapshots above 127 are preserved, not clamped. Neither method
changes lifecycle state or creates, stops, wakes or resurrects a host thread.

## Development

```sh
cargo test --workspace
cargo xtask compare dlls/kernel32 mpf-kernel32   # diff one reference dir vs its port
cargo xtask compare-all [--watch SECONDS]         # every mapped component, report in target/compare/report.txt
cargo xtask dlls                                  # the reference dlls/ inventory with port status
cargo xtask coverage
```

`cargo xtask coverage` needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and fails unless **every file** is at 100% of regions, lines and functions, naming each file and metric that falls short.

For disk-constrained development, reuse the existing `target/` directory and start
with `cargo test -p <touched-crate>` rather than creating another coverage build.
Individual files from the pinned Wine source can be read remotely without restoring
a deleted reference checkout; see [SOURCES.md](SOURCES.md#disk-light-source-comparison).
These focused checks do not replace the full coverage or live-oracle gates.

### Host runtime conformance

`cargo run -p mpf-conformance` runs source-seeded Rust cases, including four
host-only Runtime cases for event duplicates/rights, semaphores, atomic
multiwait and cross-thread wakeups. `crates/mpf-conformance/tests/runtime_cases.rs`
checks registration and execution through the production harness. These host
cases do not establish live Wine or NT ABI equivalence.

### Focused installed-Wine comparison

- **Focused live Wine:** `crates/mpf-ntdll/tests/live_runtime_oracle.rs` explicitly
  passed against installed Wine reporting `wine-11.22`, matching **55 named
  observations** for wait-any/all aliases, event/semaphore state, access ordering
  and mutant permissions. Only line endings are normalized; raw Wine/Runtime
  traces are retained in `target/live-runtime-oracle/{wine,runtime}.trace`.
  This is narrow real synchronization proof, **not full ntdll or DLL proof**;
  queued timeout races and abandonment remain unverified live.

Reproduce the focused installed-Wine comparison from the workspace root (ignored
by default, but separately run successfully):

```sh
timeout -k 5s 120s cargo test -p mpf-ntdll --offline --locked --test live_runtime_oracle -- --ignored --nocapture
```

It requires `/usr/local/bin/wine`, `/usr/bin/x86_64-w64-mingw32-gcc` and GNU
`timeout`, builds the adjacent C probe, and uses only the dedicated
`target/live-runtime-oracle/prefix` (about **381 MiB**). It needs no download,
source checkout or container image and retains its artifacts rather than deleting
them automatically.

### Container oracle configuration

`cargo run -p mpf-conformance -- --oracle shlwapi` requests a live Wine probe
in an already provisioned local image, not a source-seeded Rust-only run.

The container oracle reads `MPF_CONTAINER_RUNTIME` (default `docker`) and
`MPF_WINE_ORACLE_IMAGE` (default `mpf-wine-oracle:bookworm`) with `var_os`, storing
`OsString` values so native non-UTF-8 bytes are preserved. The runtime value is
one executable name/path, not shell text or flags. Defaults apply only when
variables are unset; empty overrides fail an explicitly requested oracle check.
It invokes `<runtime> run --rm --pull=never --network none -- <image> <dll>` without
automatic image pulls. Missing prerequisites, failed runs, missing
`oracle_version=` headers or observation mismatches fail with exit code 1, not a
skip; unknown probes/invalid syntax return 2. See
[SOURCES.md](SOURCES.md#live-conformance-oracle-configuration) for setup details.

## License

MPF is licensed under the GNU Lesser General Public License, version 2.1 or (at your option) any later version (`LGPL-2.1-or-later`). See [LICENSE](LICENSE).

## Acknowledgments

MPF is a port of, and builds on, the work of many others:

- **[Wine](https://www.winehq.org/)**: the main porting target. Wine is licensed under LGPL-2.1-or-later. Copyright the Wine project authors.
- **[Valve Proton](https://github.com/ValveSoftware/Proton)**: the Proton flavour, its `proton` script, and its patches on top of Wine. Copyright Valve Corporation. Proton is distributed under several licenses; see its `LICENSE` files.
- **[DXVK](https://github.com/doitsujin/dxvk)**: Direct3D 8/9/10/11 on Vulkan. Licensed under the zlib license. Copyright Philip Rebohle, Joshua Ashton, Robin Kertels, and Jeffrey Ellison.
- **[vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton)**: Direct3D 12 on Vulkan. Licensed under LGPL-2.1.
- **[umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)**: the Python launcher for games and tools in a UMU prefix. Licensed under GPL-3.0.

Thanks to everyone who contributed to these projects. MPF does not claim any rights to their work, and it follows the reference revisions listed in [SOURCES.md](SOURCES.md).
