# Roadmap

Port strategy: incremental, per-component, with Wine's own test suite as the
conformance target. We do not mechanically translate C; each component is
re-implemented in safe Rust with `unsafe` confined to FFI/loader edges, and the
reference target is Wine tag `wine-11.22`. A local tree (`../repos/wine`) can be
mounted in the dev container for direct comparison; disk-light source inspection
is described in [SOURCES.md](SOURCES.md#disk-light-source-comparison).

## Phase 0 — scaffold (done)

- [x] workspace + crates: mpf-pe, mpf-ntdll, mpf-kernel32, mpf-loader, mpf-cli
- [x] PE/COFF parser with synthetic-image tests
- [x] RTL unicode strings + NTSTATUS
- [x] PE mapper (headers + sections into a flat image)
- [x] podman/docker dev container + `cargo xtask compare`

## Phase 1 — loader & ntdll core (done)

- [x] base relocations (`mpf_loader::MemoryModule::relocate`, HIGHLOW/DIR64),
      import (IAT) resolution, TLS directory, delay imports (`mpf-pe` parsers
      + `mpf-cli run` pipeline with ASLR base selection)
- [x] LDR module list, PEB/TEB structures (`mpf-winnt`, offsets pinned by tests)
- [x] ntdll: RtlAllocateHeap/RtlFreeHeap (`heap`), critical sections
      (`critical_section`), full RTL unicode string API (`unicode`), object
      handle table (`object`), exception handling design (`exception::guard`
      = SEH <-> Rust panic boundary)
- [x] process init equivalent of `programs/wineboot` (`mpf-wineboot::init_prefix`)
      + `loader/main.c` (`mpf-cli run`: map -> relocate -> resolve -> PEB/TEB/LDR)

## Phase 2 — first runnable Win32 app (done)

- [x] kernel32 subset: process (`GetCurrentProcess[Id]`), threads
      (`CreateThread`/`WaitForSingleObject`, thread ids), modules
      (`GetModuleHandleW`/`GetModuleFileNameW`/`GetProcAddress` over mapped
      images), files (`CreateFileW`/`ReadFile`/`WriteFile`/`CloseHandle`)
- [x] registry: `mpf-advapi32` parses/formats wine `.reg` hives + Reg* key
      API; `mpf-wineboot` writes real `system.reg`/`user.reg` hives
      (`drive_c` prefix tree)
- [x] conformance harness `mpf-conformance`: `cargo run -p mpf-conformance`
      runs seeded cases derived from wine's `dlls/*/tests` expectations

## Phase 3 — graphics stack (done)

- [x] `mpf-user32`: headless windowing (class atoms, HWNDs, MessageBoxW,
      GetSystemMetrics, GetClientRect, DestroyWindow)
- [x] `mpf-gdi32`: headless DCs and GDI objects (GetDeviceCaps fixed
      1920x1080x32@96dpi, CreateCompatibleDC/CreateBitmap/SelectObject/DeleteObject)
- [x] `mpf-graphics`: dxvk companion detection in the prefix + dxvk.conf
      parse/format + DXVK_* env mapping; vkd3d-proton detection + changelog
      version. The D3D cores stay native companions (exactly what Proton
      ships); Rust ports come later

## Phase 4 — Proton flavour & umu (done)

- [x] `mpf-proton`: Rust equivalent of Proton's `proton` script — prefix
      setup, env vars (WINE*/PROTON_*/DXVK_*), DXVK/VKD3D companion
      selection, ASLR base, run-in-prefix (`mpf-proton run` → loader report)
- [x] `mpf-umu`: Rust port of umu-launcher — UMU_ID/GAMEID (umu-<id> →
      STEAM_COMPAT_APP_ID), `$HOME/Games/umu/<id>` prefix with `pfx`
      self-symlink, Steam Runtime bootstrap (sniper/soldier/steamrt4, no
      downloads), protonfixes (winetricks with WINEPREFIX/GAMEID), then
      run-in-prefix via `mpf-proton`

## Phase 5 — coverage (current)

- [x] the inventory: `coverage/mapping.txt` maps every tracked reference
      component to its port crate with a status; `cargo xtask dlls` prints
      the whole `dlls/` inventory classified by it
- [x] continuous reference-vs-port comparison in the dev container:
      `cargo xtask compare-all [--watch SECONDS]` diffs every mapped
      component into `target/compare/report.txt`, re-running on a timer
      with `--watch`
- [x] first port: `dlls/shlwapi` path helpers as `mpf-shlwapi`
      (string-only subset, conformance case seeded from `dlls/shlwapi/tests`)
- [x] `cargo xtask coverage` gate implemented: requires every file of every
      crate at 100% of regions, lines and functions (not a claim of a passing run)
- [x] all 747 total mapped components have port crates: 744 DLL directories
      plus `loader`, `programs/wineboot` and `include`. Full mapping:
      669 partial + 78 marked `ported`; DLL-only: 667 partial + 77 marked `ported`.
      None are marked `native` or remain unported; labels are not conformance proof
- [ ] finish all 747 mapped components, including all 744 DLL directories,
      with source-seeded conformance cases and live Wine proof

`d3dim700.dll` now has a native i386 implementation of Wine's complete
18-export exception-stub, DLL-entry and version-resource contract. The fresh
candidate's paired Wine 11.22 runtime trace matches the builtin. This is not a
Direct3D implementation; see [porting notes](crates/mpf-d3dim700-runtime/PORTING.md).

`initpki.dll` now has an x86/x64 native port of its full Wine-defined export,
stub, registration-wrapper, DLL-entry and prefer-native contract. Fresh paired
Wine 11.22 runs match the builtin on both architectures; this does not add PKI
functionality. See [porting notes](crates/mpf-initpki-runtime/PORTING.md).

`twain_32.dll` now has a source-pinned i386 native data-only PE with the single
Wine-defined `DSM_Entry` forwarder to `twaindsm.DSM_Entry`. Its runtime probe
compares builtin and native name/ordinal resolution and confirms the native
candidate path; no Source Manager code is added to this forwarding DLL. See
[porting notes](crates/mpf-twain_32-runtime/PORTING.md).

`srclient.dll` now has a native x86/x64 implementation of Wine's complete
13-export contract: eleven repeated stub exceptions, two `sfc_os` forwarders,
and the shared default `DllMain`. Source snapshots are checked against
`target/wine`; the live Wine 11.22 oracle compares every export and behavior.
This intentionally adds no System Restore functionality beyond Wine's stubs
and forwarded implementations. See
[porting notes](crates/mpf-srclient-runtime/PORTING.md).

`acledit.dll` has a partial x86/x64 native port: 113 observations per DLL
matched Wine 11.22 on each architecture, including caller SEH unwinding. Its
Wine debug logging is omitted, so the mapping remains partial; other architectures
and native OS dependencies are not covered. See [porting notes](crates/mpf-acledit-runtime/PORTING.md).

`fontsub.dll` now has x86/x64 native exports with caller-SEH and ABI checks
against Wine 11.22. It implements Wine's copy-through fallback, not real font
subsetting; missing logging keeps the mapping partial, and other architectures
remain untested. See
[porting notes](crates/mpf-fontsub-runtime/PORTING.md).

`dmusic32.dll` has native x86/x64 Wine-stub exports and a matching version
resource. Caller ABI and loader-entry behavior were checked against Wine; missing
Wine logging keeps the mapping partial, and other architectures remain untested.
These three mappings no longer treat omitted diagnostics as completed behavior. See
[porting notes](crates/mpf-dmusic32-runtime/PORTING.md).

`vga.dll` now has a source-owned x86/x64 data-only native image with no code,
entry point, imports or exports, and the complete generated version resource.
Fresh builtin/native Wine 11.22 runs passed loader identity/lifecycle, full
version-byte and resource-API comparisons, including deliberate wrong-handle
and altered-resource rejection controls. Its `ported` label covers this
source-defined x86/x64 image contract, not whole-file identity or native Windows
validation. See [porting notes](crates/mpf-vga-runtime/PORTING.md).

`msimsg.dll` now has a source-owned x86/x64 no-entry resource DLL with its
complete Unicode reboot-prompt resource. The portable model's incorrect ANSI
payload was corrected to the actual 268-byte UTF-16LE Wine build output. Fresh
Wine comparisons passed normal/datafile lifecycle, full payload/resource-API
checks and deliberate wrong-handle/resource rejection controls. Its `ported`
label covers this x86/x64 source-defined contract, not exhaustive Win32 or
native-Windows parity. See [porting notes](crates/mpf-msimsg-runtime/PORTING.md).

`msvcp140_codecvt_ids.dll` now has a native x86/x64 `no_std` DLL exporting the
four writable, zero-initialized codecvt `locale_id` objects as data at the exact
mangled names and ordinals, with winecrt0's default entry. Paired builtin/native
Wine 11.22 runs produced identical source-derived traces for exports, storage
width/placement, independent writes, repeat/thread/unload/reload lifecycle,
loader flags and 24 IAT-hooked entry cases, plus native-reference,
altered-export and missing-file controls. The existing `ported` label now also
covers this x86/x64 contract. See
[porting notes](crates/mpf-msvcp140_codecvt_ids-runtime/PORTING.md).

`bcryptprimitives.dll` now has a native x86/x64 `no_std` DLL. It exports
stdcall `ProcessPrng` at ordinal 1, imports `advapi32!SystemFunction036` and
`kernel32!DisableThreadLibraryCalls` in Wine's order, and uses winecrt0's
default entry. Paired builtin/native Wine 11.22 runs produced identical traces
matching the source-derived traces:

- real calls at 12 sizes
- 12 x64 / 8 x86 IAT-hooked backend cases (low-byte `BOOLEAN`, last error,
  `ULONG_MAX` chunk split)
- three invalid-buffer faults (`c0000005`)
- 24 entry cases
- native-reference, altered-export and missing-file controls

The existing `ported` label now also covers this x86/x64 contract. See
[porting notes](crates/mpf-bcryptprimitives-runtime/PORTING.md).

`mferror.dll` now has a source-owned x86/x64 no-entry resource DLL. Its
`RT_MESSAGETABLE` holds 101 messages in 33 languages built from `mferror.mc`
and the pinned `po/*.po` files exactly as `wmc` does. Paired builtin/native
Wine 11.22 runs produced identical traces: every leaf, `FormatMessageW` output
for all 3,333 messages, normal and datafile lifecycles, language fallbacks,
and native-reference, altered-text and missing-file controls. The existing
`ported` label now also covers this x86/x64 contract. See
[porting notes](crates/mpf-mferror-runtime/PORTING.md).

`shdoclc.dll` now has a source-owned x86/x64 data-only resource DLL. Its 118
leaves (one context menu in 48 languages, two string blocks in 35 and 34
languages, and `ERROR.HTM`) are built from `shdoclc.rc` and the pinned
`po/*.po` files exactly as `wrc` and `winebuild` do. Paired builtin/native
Wine 11.22 runs produced identical traces: every leaf, normal and datafile
lifecycles, language fallbacks, `LoadStringW`, `LoadMenuIndirectW` walks, and
native-reference, altered-text and missing-file controls. The existing
`ported` label now also covers this x86/x64 contract. See
[porting notes](crates/mpf-shdoclc-runtime/PORTING.md).

`tzres.dll` now has a source-owned x86/x64 data-only resource DLL. Its 2,795
`RT_STRING` leaves (426 time-zone strings in 21 languages) are built from
`tzres.rc` and the pinned `po/*.po` files by the shared data-only builder.
Paired builtin/native Wine 11.22 runs produced identical traces: every leaf,
normal and datafile lifecycles, language fallbacks, `LoadStringW`, and
native-reference, altered-text and missing-file controls. The mapping entry
moves from `partial` to `ported` for this x86/x64 contract. See
[porting notes](crates/mpf-tzres-runtime/PORTING.md).

`apisetschema.dll` now has a source-owned x86/x64 data-only native image.
Its complete 672-entry version-6 namespace is generated from the pinned spec
and byte-identical to Wine's `.apiset` section. Paired Wine 11.22 runs matched
loader/datafile/image-resource lifecycles, the startup `PEB::ApiSetMap`, all
entry values and presence results, edge-name queries and loader resolutions.
Controls verify altered-map consumption, invalid-version rejection and missing
native-file rejection. The mapping moves from `partial` to `ported` for this
x86/x64 image contract, not replacement ntdll code or native-Windows proof. See
[porting notes](crates/mpf-apisetschema-runtime/PORTING.md).

`wmilib.sys` now has a source-owned x86/x64 native image with Wine's
nonexported, zero-returning driver entry and all five unknown-signature
exception stubs. Paired Wine 11.22 runs matched repeated 131-line traces:
75 entry cases, 30 stub catches, 10 returning-backend retry cases, real caller
SEH/finally continuation, and loader/thread/unload/reload behavior. Diagnostic
stderr also matches (31 x64 / 62 WoW64 lines), normalizing only absolute PCs.
Entry/export/payload corruption and missing-file controls passed in both lanes.
Sub-page alignment preserves Wine's driver classification; x86 stubs are
position-independent because Wine skips relocation for that geometry. The
mapping moves from `partial` to `ported` for this source-defined stub contract,
not actual WMI functionality. See
[porting notes](crates/mpf-wmilib-runtime/PORTING.md).

`stdole32.tlb` now has a source-owned x86/x64 data-only PE wrapper. Rust
generates its complete 4,078-byte Win32 SLTG typelib, registration script and
version resource from the pinned IDL/writer contract, without invoking WIDL
or embedding a builtin payload. Paired Wine 11.22 runs matched repeated
163-line traces covering all resources, three loader modes, refcounts/unload,
and the six-type COM inventory (17 fields, 11 methods, 24 parameters).
Meaningful VARTYPE/registration mutations, corrupted SLTG, wrong-handle,
installed-overlay and missing-native controls passed. Only six source-proven
uninitialized name-padding bytes can be normalized; the observed payloads
match without masking. The mapping moves from `partial` to `ported` for this
data-module contract, not an Automation engine. See
[porting notes](crates/mpf-stdole32-runtime/PORTING.md).

`mf3216.dll` now has a source-owned x86/x64 native DLL with both Wine-spec
exception stubs and winecrt0's default BOOL entry. Paired Wine 11.22 runs
matched repeated 2,918-line traces: 2,880 guarded entry cases, 12 stub catches,
four returning-backend retries, positive caller SEH, and real loader/thread/
unload/reload behavior. All 13 x64 / 26 WoW64 exception diagnostics are retained
and compared. Entry/export/payload mutations over the actual builtin and native
files, plus missing-native controls, passed. The legacy model's separate live
test still needs its absent `target/oracle` fixture; it was not removed. The
mapping moves from `partial` to `ported` for this stub/entry contract, not
metafile conversion. See
[porting notes](crates/mpf-mf3216-runtime/PORTING.md).

`d3d12core.dll` now has a source-owned x86/x64 native DLL with the pinned
spec's two callable exception stubs: `D3D12GetInterface` and
`D3D12SDKVersion` (code, not data). Paired Wine 11.22 runs matched repeated
2,918-line traces, including 2,880 guarded default-entry cases, real caller
SEH/finally continuation, retries, loader lifecycle and complete exception
diagnostics. Entry/export/payload corruption and missing-native controls
passed on both architectures. The mapping moves from `partial` to `ported`
for this stub/entry contract, not Direct3D functionality or vkd3d. See
[porting notes](crates/mpf-d3d12core-runtime/PORTING.md).

`ksuser.dll` now has a source-owned x86/x64 native DLL with all four Wine-spec
exception stubs, default BOOL entry and complete 864-byte version resource.
Paired Wine 11.22 runs matched repeated 2,935-line main traces, all exception
diagnostics and 31-line resource lifecycle traces. The source-derived version
5.3.0.900 payload matches byte-for-byte; only three valueless-container type
words from windres are normalized during construction. Normal, datafile and
image-resource loads, altered-version/wrong-handle controls, real builtin
mutation overlays and missing-native rejection passed. The mapping moves
from `partial` to `ported` for this stub/resource contract, not kernel-streaming
functionality. See [porting notes](crates/mpf-ksuser-runtime/PORTING.md).

`wlanui.dll` now has a source-owned x86/x64 native DLL with six Wine-spec
exception stubs, default BOOL entry and the source-required prefer-native
characteristic. Paired Wine 11.22 runs matched repeated 2,946-line API traces
and complete exception diagnostics. Each lane also passed 24 actual
system-directory competition cases across both builtin/native preference bits
and default/native/builtin/disabled load orders. Mapped markers and distinct
fingerprints prove the selected bytes; the builtin's bit, not the native
candidate's, controls default preference. Mutation and no-fallback controls
passed. The mapping moves from `partial` to `ported` for this stub/header/
loader-policy contract, not WLAN UI functionality. See
[porting notes](crates/mpf-wlanui-runtime/PORTING.md).

`xpssvcs.dll` now has a source-owned x86/x64 native DLL with all nine Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 2,967-line API traces and complete
56-line x64 / 111-line WoW64 diagnostics. Each probe covers 2,880 guarded
entry calls, 54 stub catches, a positive caller-SEH control and 18 retry cases.
All 24 system-directory competition cases passed per lane, checking both
preference bits, explicit/default/disabled orders, mapped markers and distinct
fingerprints. Mutation and missing-native rejection controls passed. The
mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not XPS functionality. See
[porting notes](crates/mpf-xpssvcs-runtime/PORTING.md).

`msdelta.dll` now has a source-owned x86/x64 native DLL with all 15 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 3,009-line API traces and complete
92-line x64 / 183-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
90 stub catches, one positive caller-SEH control and 30 retry cases. Both
24-case system-directory competition matrices and all mutation/no-fallback
controls passed per architecture. Two x86 aggregate runs strictly rejected
extra reference-side `safe_close()` diagnostics; the standalone baseline and
unchanged focused paired confirmation passed separately, without suppression.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not delta-compression functionality. See
[porting notes](crates/mpf-msdelta-runtime/PORTING.md).

`svrapi.dll` now has a source-owned x86/x64 native DLL with all 20 Wine-spec
exception stubs and the default BOOL entry. Unlike the preceding prefer-native
modules, its source requires bit 0x10 clear; the builder and oracle reject an
accidentally added bit. Paired Wine 11.22 runs matched repeated 3,044-line API
traces and complete 122-line x64 / 243-line WoW64 diagnostics. Each probe covers
2,880 entry calls, 120 stub catches, one caller-SEH control and 40 retry cases.
The full 24-case policy matrices prove the ordinary source-default winner is
builtin. All mutation/no-fallback controls passed. An x64 aggregate rejected an
extra reference-side `safe_close()` diagnostic; unchanged focused pairing passed.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not network-management functionality. See
[porting notes](crates/mpf-svrapi-runtime/PORTING.md).

`dhcpcsvc6.dll` now has a source-owned x86/x64 native DLL with all 22 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 3,058-line API traces and complete
134-line x64 / 267-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
132 stub catches, one positive caller-SEH control and 44 retry cases. All
24-case system-directory policy matrices and mutation/no-fallback controls
passed per architecture. An x64 aggregate rejected an extra reference-side
`safe_close()` diagnostic; unchanged focused pairing passed without filtering.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not DHCPv6 functionality. See
[porting notes](crates/mpf-dhcpcsvc6-runtime/PORTING.md).

`wmasf.dll` now has a source-owned x86/x64 native DLL with all 35 Wine-spec
exception stubs, preserving nonalphabetical source ordinals independently of
the sorted PE name table. Default BOOL entry and prefer-native behavior match
the source. Paired Wine 11.22 runs matched repeated 3,149-line API traces and
complete 212-line x64 / 423-line WoW64 diagnostics. Each probe covers 2,880 entry
calls, 210 stub catches, one positive caller-SEH control and 70 retry cases.
All 24-case policy matrices and mutation/no-fallback controls passed per
architecture. An x86 paired attempt rejected an extra reference-side
`safe_close()` diagnostic; unchanged confirmation passed without filtering.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not ASF media functionality. See
[porting notes](crates/mpf-wmasf-runtime/PORTING.md).

`utildll.dll` now has a source-owned x86/x64 native DLL with all 36 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 3,156-line API traces and complete
218-line x64 / 435-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
216 stub catches, one positive caller-SEH control and 72 retry cases. All
24-case system-directory policy matrices and mutation/no-fallback controls
passed per architecture on the first attempt. The mapping moves from `partial`
to `ported` for this stub/entry/loader-policy contract, not terminal-services
functionality. See [porting notes](crates/mpf-utildll-runtime/PORTING.md).

`feclient.dll` now has a source-owned x86/x64 native DLL with all 50 Wine-spec
exception stubs, preserving nonalphabetical source ordinals, default BOOL entry
and ordinary bit-clear DLL characteristics. Paired Wine 11.22 runs matched
repeated 3,254-line API traces and complete 302-line x64 / 603-line WoW64
diagnostics. Each probe covers 2,880 entry calls, 300 stub catches, one positive
caller-SEH control and 100 retry cases. All 24-case system-directory matrices
and mutation/no-fallback controls passed per architecture. An initial x86
paired run rejected an extra `safe_close()` diagnostic; unchanged confirmation
passed without filtering. The mapping moves from `partial` to `ported` for
this stub/entry/loader-policy contract, not encryption or data-protection
functionality. See [porting notes](crates/mpf-feclient-runtime/PORTING.md).

`npptools.dll` now has a source-owned x86/x64 native DLL with all 60 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 3,324-line API traces and complete
362-line x64 / 723-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
360 stub catches, one positive caller-SEH control and 120 retry cases. Both
24-case system-directory matrices and all strict mutation/no-fallback controls
passed per architecture. An initial x64 paired run rejected an extra
reference-side `safe_close()` diagnostic; unchanged confirmation passed.
An earlier x86 baseline confirmation exposed substring-only rejection checks;
full-output validators now reject extra diagnostics. The same hardening was
backported to the seven preceding DLL oracles; all 306 retained negative and
181 positive captures pass retrospective strict replay, not new live pairing.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not packet capture. See
[porting notes](crates/mpf-npptools-runtime/PORTING.md).

`samlib.dll` now has a source-owned x86/x64 native DLL with all 65 Wine-spec
exception stubs, preserving source ordinals, default BOOL entry and prefer-native
behavior. Count-sized coverage replaces 64-bit export masks, with boundary
checks for ordinals 63/64/65. Paired Wine 11.22 runs matched repeated 3,359-line
API traces and complete 392-line x64 / 783-line WoW64 diagnostics. Each probe
covers 2,880 entry calls, 390 stub catches, one caller-SEH control and 130 retry
cases. Both 24-case policy matrices and all strict mutation/no-fallback controls
passed per architecture on the first attempt. The mapping moves from `partial`
to `ported` for this stub/entry/loader-policy contract, not account-management
functionality. See [porting notes](crates/mpf-samlib-runtime/PORTING.md).

`regapi.dll` now has a source-owned x86/x64 native DLL with all 69 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
Paired Wine 11.22 runs matched repeated 3,387-line API traces and complete
416-line x64 / 831-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
414 stub catches, one positive caller-SEH control and 138 retry cases. Count-sized
tracking and ordinal-boundary tests avoid 64-export limits. All 24-case policy
matrices and strict mutation/no-fallback controls passed per architecture on
the first attempt. The mapping moves from `partial` to `ported` for this
stub/entry/loader-policy contract, not terminal-server-management functionality.
See [porting notes](crates/mpf-regapi-runtime/PORTING.md).

`resutils.dll` now has a source-owned x86/x64 native DLL with all 71 Wine-spec
exception stubs, default BOOL entry and source-required prefer-native bit.
`IMPORTLIB = resutils` is a build output, not an extra runtime dependency.
Paired Wine 11.22 runs matched repeated 3,401-line API traces and complete
428-line x64 / 855-line WoW64 diagnostics. Each probe covers 2,880 entry calls,
426 stub catches, one caller-SEH control and 142 retry cases. Both 24-case policy
matrices and strict mutation/no-fallback controls passed per architecture on
the first attempt. The mapping moves from `partial` to `ported` for this
stub/entry/loader-policy contract, not cluster-resource-service functionality.
See [porting notes](crates/mpf-resutils-runtime/PORTING.md).

`winbio.dll` now has a source-owned x86/x64 native DLL with all 74 named
Wine-spec exception stubs, default BOOL entry and ordinary bit-clear DLL flags.
Explicitly numbered `WinBioNotifyPasswordChange @1` and
`_BioLogonIdentifiedUser @2` remain named exports, not NONAME slots. Paired
Wine 11.22 runs matched repeated 3,422-line API traces and complete 446-line x64 /
891-line WoW64 diagnostics. Each probe covers 2,880 entry calls, 444 stub catches,
one caller-SEH control and 148 retry cases. Both 24-case policy matrices and
strict mutation/no-fallback controls passed per architecture on the first
attempt. A separate legacy export-inventory test still needs absent
`target/oracle` fixtures; the installed-Wine native proof is independent.
The mapping moves from `partial` to `ported` for this stub/entry/loader-policy
contract, not biometric authentication. See
[porting notes](crates/mpf-winbio-runtime/PORTING.md).

`strmdll.dll` now has a source-owned x86/x64 native DLL with five Wine-spec
exception stubs, default BOOL entry, prefer-native bit and complete 876-byte
version resource. Source-derived version 4.1.0.3936 bytes match Wine exactly;
normalization corrects three valueless-container types and two WRC container
lengths, including trailing alignment. Paired Wine 11.22 runs matched repeated
2,942-line API traces, complete 32-line x64 / 63-line WoW64 diagnostics and
31-line resource lifecycle traces. All resource/version queries, normal/datafile/
image-resource loads, wrong-handle/altered-version controls and both 24-case
policy matrices passed. An initial x64 reference-policy run rejected an extra
`safe_close()` diagnostic; unchanged confirmation passed without filtering.
The mapping moves from `partial` to `ported` for this stub/resource/loader-policy
contract, not media streaming. See
[porting notes](crates/mpf-strmdll-runtime/PORTING.md).

`pwrshplugin.dll` now has a source-owned x86/x64 native DLL with twelve Wine-spec
exception stubs, default BOOL entry, ordinary bit-clear DLL policy and complete
928-byte version resource. Source-derived version 6.3.9600.16384 bytes match Wine
exactly; resource normalization accounts for WRC container alignment, including
a length high-byte carry. Paired Wine 11.22 runs matched repeated 2,991-line API
traces, complete 74-line x64 / 147-line WoW64 diagnostics and 31-line resource
lifecycle traces. All resource/version queries, normal/datafile/image-resource
loads, strict negative controls and both 24-case policy matrices passed per
architecture. The first x86 native-policy attempt strictly rejected an extra
`safe_close()` diagnostic; unchanged full confirmation passed without filtering.
The failed attempt remains recorded separately. The mapping moves from `partial`
to `ported` for this stub/resource/loader-policy contract, not functional
PowerShell, CLR or WSMan services. See
[porting notes](crates/mpf-pwrshplugin-runtime/PORTING.md).

`xpsprint.dll` now has a source-owned x86/x64 native DLL with five Wine-spec
exception stubs, a distinct default BOOL entry, prefer-native policy and complete
912-byte version resource. Ordinal-only exports 3 and 5 pass literal ordinal
exception payloads; named exports pass persistent name pointers. Exported `DllMain`
at ordinal 4 raises and is distinct from the successful loader entry. Source-derived
version 7.0.6002.18363 bytes match Wine exactly. Paired Wine 11.22 runs matched
repeated 2,940-line API traces, complete 30-line x64 / 59-line WoW64 diagnostics
and 31-line resource lifecycle traces. All resource/version queries, strict negative
controls and both 24-case policy matrices passed per architecture. The first x64
and first two x86 attempts strictly rejected extra `safe_close()` diagnostics;
unchanged full confirmations passed without filtering, and every failed attempt
remains recorded. The mapping moves from `partial` to `ported` for this
stub/entry/resource/loader-policy contract, not functional XPS printing. See
[porting notes](crates/mpf-xpsprint-runtime/PORTING.md).

`d3d8thk.dll` now has a source-owned x86/x64 native DLL with 56 named Wine-spec
exception stubs in literal source ordinal order, a distinct default BOOL entry,
ordinary bit-clear DLL policy and complete 884-byte version resource.
Source-derived version 5.3.2600.5512 bytes match Wine exactly; resource
normalization changes only three valueless-container types. Paired Wine 11.22
runs matched repeated 3,299-line API traces, complete 338-line x64 / 675-line
WoW64 normalized diagnostics and 31-line resource lifecycle traces. Each trace
covers 2,880 guarded entry cases, 336 stub calls, 337 catches including one
local control, and 112 retries. All resource/version queries, strict negative
controls and both 24-case policy matrices passed per architecture. The first
x86 attempt strictly rejected an extra reference-side `safe_close()` diagnostic;
the unchanged full confirmation passed without filtering, and the failed attempt
remains recorded. Independent retained-artifact audit passed 22,449 checks.
The mapping moves from `partial` to `ported` for this
stub/entry/resource/loader-policy contract, not functional Direct3D or
DirectDraw thunks. See
[porting notes](crates/mpf-d3d8thk-runtime/PORTING.md).

`d3dim.dll` now has a source-owned i686 native DLL with 13 named Wine-spec
exception stubs in literal source ordinal order, verified default-entry behavior,
ordinary bit-clear DLL policy and a complete 936-byte version resource. Paired
Wine 11.22 runs matched repeated 2,998-line API traces, 159-line normalized x86
diagnostics and 31-line resource traces. Each trace covers 78 stub calls, 79
catches and 26 retries. All strict controls and both 24-case policy matrices
passed; the final independent audit found no unexplained diagnostics. The mapping
moves from `partial` to `ported` for this stub/entry/resource/loader-policy
contract, not a functional Direct3D backend. See
[porting notes](crates/mpf-d3dim-runtime/PORTING.md).

Current ntdll work remains **partial**: the shared blocking in-process
`mpf_ntdll::runtime::Runtime` shares a handle table, object store and wait queue
across clones, with rights-preserving/reducing duplicates, condition-variable
host waits, atomic wait-all, alias-aware wait-any, relative monotonic timeouts and
locked signal-and-wait. The latter follows the live-observed in-process
signal-access-first validation order, preserves signaling on timeout, and requires
`SYNCHRONIZE` to signal a mutant. It does not promise native scheduling/handoff;
Wine's server path has different mixed-invalid ordering. This is not an NT ABI or
wineserver; mutant abandonment is explicit. Separately, `Thread::suspend`
and `Thread::resume` model previous-count results, the 127 suspend limit,
zero-count resume and terminated-thread rules, without host scheduling or
lifecycle changes. These additions do not finish ntdll.

Evidence is distinct: Wine `wine-11.22` source-seeded cases describe expected
behavior; public-API host runtime tests exercise the Rust models. Four Runtime
cases are registered in the default `mpf-conformance` harness (events/rights,
semaphores, atomic multiwait, cross-thread wakeups). Neither source seeding nor
host/CLI tests establish live Wine agreement.

The opt-in `crates/mpf-ntdll/tests/live_runtime_oracle.rs` was explicitly run
successfully against installed Wine reporting `wine-11.22`: **132 named
observations matched**, normalizing only line endings, with raw Wine/Runtime
traces retained in `target/live-runtime-oracle/`. This is narrow real live
synchronization proof (aliases, event/semaphore state, access ordering, mutant
permissions and signal-and-wait), not full ntdll or DLL proof. Three unsupported
process-signal cases are asserted as native-only observations, not Rust proof. Queued timeout races and abandonment
remain unverified live. The dedicated prefix occupies about **382 MiB**; no
checkout, image or download is needed. See
[README.md](README.md#conformance-evidence-and-oracle) for the bounded,
`--offline --locked` reproduction command and prerequisites.

The separate container `--oracle <dll>` path requires a real Wine probe in a
local image. Its runtime/image overrides preserve `OsString` bytes, default only
when unset, and fail when empty. The invocation is
`<runtime> run --rm --pull=never --network none -- <image> <dll>`; missing images
fail rather than pull or skip.

**Validation status:** ntdll + conformance: **2,175 passed**, including the
doctest; one opt-in test is ignored by default but separately passed above.
Workspace check/Clippy/fmt are clean. Workspace tests: **14,616 passed, 41 failed
across 39 targets**, all failures due to missing fixtures. Scoped coverage:
`thread.rs`/`cases.rs` 100% regions/lines/functions; `runtime.rs` 91.14% regions,
97.34% lines, 100% functions; `oracle.rs` 99.57% regions. The unchanged per-file
**100% coverage gate remains unmet**; full coverage has **not passed**.

**Remaining blockers:** absent `target/wine` source/test fixtures and
`target/oracle` Wine runner/DLL/probe/prefix fixtures block workspace fixture
tests. The absent `oracle/wine` build context and local Docker image
`mpf-wine-oracle:bookworm` block the container oracle, not the working focused
installed-Wine oracle. ntdll remains partial and Phase 5 remains open.

Definition of done for Phase 5: all 747 mapped components, including every
`dlls/` component, are ported (no permanent skip or `out-of-scope` status), each
port has source-seeded conformance cases and live Wine proof, and all gates are
green. Components skipped during triage stay open until ported. Alias and forwarder DLLs (for example `d3dx9_24` or `msvcr70`) also
get their own port crate, each with a conformance case that proves the alias
resolves to the ported implementation. `native` is not a final status for
them.

## Phase 6 — game acceptance (planned)

- [ ] Phase 5 done, and the port runs real Windows games and applications
      with results comparable to upstream Wine, verified per title
