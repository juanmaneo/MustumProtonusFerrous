> **⚠️ Work in progress.** MPF is in early development and cannot run Windows applications yet. Phases 0–4 are done: the PE loader, a subset of ntdll, kernel32 and advapi32, headless user32 and gdi32, the dxvk/vkd3d configuration layer, and Rust versions of Proton's `proton` script and umu-launcher (`mpf-proton`, `mpf-umu`). Phase 5 remains in progress; ntdll is still partial. APIs, crate layout, and behavior will change without notice. Do not use it for anything that needs to work.

# Mustum Protonus Ferrous (MPF)

The full name is a joke. **Mustum** is Latin for young wine (must), so the project is the younger Wine. **Protonus** gives it a Latin ending to match Valve's Proton, the flavour it follows. **Ferrous** (iron) is for the Rust implementation. In short, the project is just called Mustum, since it is the younger Wine.

A Rust port of Wine (Proton flavour), built incrementally, one component at a time.

All **747 total components** in `coverage/mapping.txt` have port crates: **744 DLL
directories + `loader` + `programs/wineboot` + `include`**. The full mapping has
**671 partial + 76 marked `ported`**; DLL-only totals are **670 partial + 74 marked
`ported`**. No mapping entries are `native` or unported; these labels are not proof
of complete API coverage or live Wine conformance.

The native x86/x64 [`vga.dll` image](crates/mpf-vga-runtime/PORTING.md) and
[`msimsg.dll`](crates/mpf-msimsg-runtime/PORTING.md) now have Wine-checked loader
and full resource behavior. Both have no executable module code; they are not
a VGA driver or installer implementation. Build them with `cargo xtask vga-dll`
and `cargo xtask msimsg-dll`, without Windows Rust libraries.

The native i386 [`d3dim700.dll`](crates/mpf-d3dim700-runtime/PORTING.md)
implements Wine's 18 unknown-signature exception stubs, entry, and version
resource; paired Wine 11.22 runtime traces match. It is not a Direct3D 7
implementation; `cargo xtask d3dim700-dll --build-std` builds it.

The native x86/x64 [`msvcp140_codecvt_ids.dll`](crates/mpf-msvcp140_codecvt_ids-runtime/PORTING.md)
exports Wine's four writable codecvt `locale_id` data objects with the default
winecrt0 entry; `cargo xtask msvcp140_codecvt_ids-dll` builds it.

The native x86/x64 [`bcryptprimitives.dll`](crates/mpf-bcryptprimitives-runtime/PORTING.md)
exports Wine's `ProcessPrng` over advapi32 `SystemFunction036`, split into
`ULONG_MAX` chunks; `cargo xtask bcryptprimitives-dll` builds it.

The native x86/x64 [`mferror.dll`](crates/mpf-mferror-runtime/PORTING.md) is a
no-entry resource DLL whose 33-language message table is byte-identical to
Wine's `wmc` output; `cargo xtask mferror-dll` builds it.

The native x86/x64 [`shdoclc.dll`](crates/mpf-shdoclc-runtime/PORTING.md) is a
data-only resource DLL whose 118 menu, string-table and HTML leaves are
byte-identical to Wine's `wrc` output; `cargo xtask shdoclc-dll` builds it.

The native x86/x64 [`tzres.dll`](crates/mpf-tzres-runtime/PORTING.md) is a
data-only resource DLL whose 2,795 time-zone string-table leaves in 21
languages are byte-identical to Wine's `wrc` output; `cargo xtask tzres-dll`
builds it.

The native x86/x64 [`apisetschema.dll`](crates/mpf-apisetschema-runtime/PORTING.md)
provides Wine's complete 672-entry API-set namespace in a read-only `.apiset`
section. Its startup `PEB::ApiSetMap` and loader behavior match Wine 11.22;
`cargo xtask apisetschema-dll` builds it.

The native x86/x64 [`wmilib.sys`](crates/mpf-wmilib-runtime/PORTING.md)
provides Wine's zero-returning driver entry and five exception-only stub
exports, including retry and caller-SEH behavior. It is not a WMI
implementation; `cargo xtask wmilib-sys` builds it.

The native x86/x64 [`stdole32.tlb`](crates/mpf-stdole32-runtime/PORTING.md)
contains Wine's complete Win32 SLTG typelib and registration/version resources.
Its six-type COM inventory and full resource behavior match Wine 11.22;
`cargo xtask stdole32-tlb` builds it without Windows Rust libraries.

The native x86/x64 [`mf3216.dll`](crates/mpf-mf3216-runtime/PORTING.md)
provides Wine's two exception-only exports and default DLL entry, with paired
caller-SEH, retry and loader checks; `cargo xtask mf3216-dll` builds it.
It does not implement metafile conversion.

The native x86/x64 [`d3d12core.dll`](crates/mpf-d3d12core-runtime/PORTING.md)
provides Wine's two callable exception stubs, including `D3D12SDKVersion`
(which is code at this pin, not data). `cargo xtask d3d12core-dll` builds it;
this is not a Direct3D implementation.

The native x86/x64 [`ksuser.dll`](crates/mpf-ksuser-runtime/PORTING.md)
provides Wine's four exception stubs, default DLL entry and complete version
resource. `cargo xtask ksuser-dll` builds it; no kernel-streaming functionality
is implemented by this stub-only source contract.

The native x86/x64 [`wlanui.dll`](crates/mpf-wlanui-runtime/PORTING.md)
provides Wine's six exception stubs and `--prefer-native` image flag.
Paired API and real system-directory load-preference checks pass;
`cargo xtask wlanui-dll` builds it. It does not implement WLAN UI.

The native x86/x64 [`xpssvcs.dll`](crates/mpf-xpssvcs-runtime/PORTING.md)
provides Wine's nine exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask xpssvcs-dll` builds it. It does not implement XPS processing.

The native x86/x64 [`msdelta.dll`](crates/mpf-msdelta-runtime/PORTING.md)
provides Wine's 15 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask msdelta-dll` builds it. It does not implement delta compression.

The native x86/x64 [`svrapi.dll`](crates/mpf-svrapi-runtime/PORTING.md)
provides Wine's 20 exception stubs with the ordinary bit-clear DLL policy.
Paired API and system-directory competition checks pass;
`cargo xtask svrapi-dll` builds it. It does not implement network management.

The native x86/x64 [`dhcpcsvc6.dll`](crates/mpf-dhcpcsvc6-runtime/PORTING.md)
provides Wine's 22 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask dhcpcsvc6-dll` builds it. It does not implement DHCPv6 networking.

The native x86/x64 [`wmasf.dll`](crates/mpf-wmasf-runtime/PORTING.md)
provides Wine's 35 exception stubs in source ordinal order, plus prefer-native
image/loader behavior. `cargo xtask wmasf-dll` builds it; paired API and policy
checks pass. It does not implement ASF media processing.

The native x86/x64 [`utildll.dll`](crates/mpf-utildll-runtime/PORTING.md)
provides Wine's 36 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask utildll-dll` builds it. It does not implement terminal services.

The native x86/x64 [`feclient.dll`](crates/mpf-feclient-runtime/PORTING.md)
provides Wine's 50 exception stubs with source-order ordinals and the ordinary
bit-clear DLL policy. `cargo xtask feclient-dll` builds it; paired API and policy
checks pass. It does not implement encryption or enterprise data protection.

The native x86/x64 [`npptools.dll`](crates/mpf-npptools-runtime/PORTING.md)
provides Wine's 60 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask npptools-dll` builds it. It does not implement packet capture.

The native x86/x64 [`samlib.dll`](crates/mpf-samlib-runtime/PORTING.md)
provides Wine's 65 exception stubs with source-order ordinals and prefer-native
image/loader behavior. `cargo xtask samlib-dll` builds it; paired API and policy
checks pass. It does not implement Security Account Manager functionality.

The native x86/x64 [`regapi.dll`](crates/mpf-regapi-runtime/PORTING.md)
provides Wine's 69 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask regapi-dll` builds it. It does not implement terminal-server management.

The native x86/x64 [`resutils.dll`](crates/mpf-resutils-runtime/PORTING.md)
provides Wine's 71 exception stubs and prefer-native image/loader behavior.
Paired API and system-directory competition checks pass;
`cargo xtask resutils-dll` builds it. It does not implement cluster resource services.

The native x86/x64 [`winbio.dll`](crates/mpf-winbio-runtime/PORTING.md)
provides Wine's 74 named exception stubs, including explicit ordinals 1 and 2,
and ordinary bit-clear DLL policy. `cargo xtask winbio-dll` builds it; paired API
and policy checks pass. It does not implement biometric authentication.

The native x86/x64 [`strmdll.dll`](crates/mpf-strmdll-runtime/PORTING.md)
provides Wine's five exception stubs, complete 876-byte version resource and
prefer-native image/loader behavior. `cargo xtask strmdll-dll` builds it;
paired API, resource and policy checks pass. It does not implement media streaming.

The native x86/x64 [`pwrshplugin.dll`](crates/mpf-pwrshplugin-runtime/PORTING.md)
provides Wine's twelve exception stubs, complete 928-byte version resource and
ordinary bit-clear DLL policy. `cargo xtask pwrshplugin-dll` builds it; paired
API, resource and policy checks pass. It does not implement PowerShell or WSMan.

The native x86/x64 [`xpsprint.dll`](crates/mpf-xpsprint-runtime/PORTING.md)
provides Wine's five exception stubs, including ordinal-only exports and a raising
`DllMain` export distinct from the loader entry, plus its complete 912-byte version
resource and prefer-native policy. `cargo xtask xpsprint-dll` builds it; paired API,
resource and policy checks pass. It does not implement XPS printing.

The native x86/x64 [`d3d8thk.dll`](crates/mpf-d3d8thk-runtime/PORTING.md)
provides Wine's 56 exception stubs in source ordinal order, default DLL entry,
complete 884-byte version resource and ordinary bit-clear loader policy.
`cargo xtask d3d8thk-dll` builds it; paired API, resource and policy checks pass.
It does not implement Direct3D or DirectDraw thunks.

The native i686 [`d3dim.dll`](crates/mpf-d3dim-runtime/PORTING.md) provides Wine's
13 exception stubs in source ordinal order, default DLL entry behavior, complete
936-byte version resource and ordinary bit-clear loader policy. `cargo xtask
d3dim-dll` builds it; paired API, resource and policy checks pass. It does not
implement a Direct3D backend.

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

`Runtime::signal_and_wait` signals an event, releases one semaphore unit or
releases one mutant recursion level, then checks/registers a target wait under
the same runtime lock. It follows Wine's live-observed in-process validation
order: signal handle/rights, wait handle/rights, then signal ownership/limits.
Failed validation does not change signal state; a timeout after signaling does
not undo that signal. Mutant signaling requires `SYNCHRONIZE`, unlike ordinary
owner release through a zero-rights handle. This is not a native scheduling or
thread-handoff guarantee; Wine's server path has different mixed-invalid ordering.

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

### Conformance evidence and oracle

- **Source-seeded:** `cargo run -p mpf-conformance` runs Rust cases derived from
  Wine expectations, including four host-only Runtime cases for event
  duplicates/rights, semaphores, atomic multiwait and cross-thread wakeups.
- **Host runtime tests:** `runtime_waits.rs`, `thread_suspend_resume.rs` in
  `crates/mpf-ntdll/tests/` and `crates/mpf-conformance/tests/runtime_cases.rs`
  exercise the public Rust models/harness. These and CLI configuration tests are
  not live Wine or NT ABI proof.
- **Focused live Wine:** `crates/mpf-ntdll/tests/live_runtime_oracle.rs` explicitly
  passed against installed Wine reporting `wine-11.22`, matching **132 named
  observations** for wait-any/all aliases, event/semaphore state, access ordering,
  mutant permissions and signal-and-wait. Three unsupported process-signal cases
  are asserted separately as native ABI observations, not Rust runtime proof. Only line endings are normalized; raw Wine/Runtime
  traces are retained in `target/live-runtime-oracle/{wine,runtime}.trace`.
  This is narrow real synchronization proof, **not full ntdll or DLL proof**;
  queued timeout races and abandonment remain unverified live.
- **Container oracle:** `cargo run -p mpf-conformance -- --oracle shlwapi` requests
  a separate real Wine probe in an already provisioned local container image.
  Source inspection and host-only success are not live Wine evidence.

Reproduce the focused installed-Wine comparison from the workspace root (ignored
by default, but separately run successfully):

```sh
timeout -k 5s 120s cargo test -p mpf-ntdll --offline --locked --test live_runtime_oracle -- --ignored --nocapture
```

It requires `/usr/local/bin/wine`, `/usr/bin/x86_64-w64-mingw32-gcc` and GNU
`timeout`, builds the adjacent C probe, and uses only the dedicated
`target/live-runtime-oracle/prefix` (about **382 MiB**). It needs no download,
source checkout or container image and retains its artifacts rather than deleting
them automatically.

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

**Validation status:** ntdll + conformance tests: **2,175 passed**, including the
doctest; one opt-in test is ignored by default but separately passed above.
Workspace check/Clippy/fmt are clean. Workspace tests: **14,616 passed, 41 failed
across 39 targets**, all failures due to missing fixtures.

Scoped coverage: `thread.rs` and `cases.rs` are at 100% regions/lines/functions;
`runtime.rs` has 91.14% regions, 97.34% lines, 100% functions; `oracle.rs` has
99.57% regions. The unchanged per-file **100% gate remains unmet**; full coverage
has **not passed**.

**Remaining blockers:** `target/wine` source/test fixtures and `target/oracle`
Wine runner/DLL/probe/prefix fixtures are absent, blocking workspace fixture
tests. The container oracle is separately blocked by the absent `oracle/wine`
build context and local Docker image `mpf-wine-oracle:bookworm`. These do not
block the working focused installed-Wine oracle. ntdll and Phase 5 remain unfinished.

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
