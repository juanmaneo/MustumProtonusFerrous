# `version` Phase 5 port

Reference: pinned Wine 11.22 source under `target/wine`. The source oracle for this DLL is `target/wine/dlls/version/`; live behavior tests use the Wine runtime harnesses under `tests/`, with generated artifacts confined to `target/`.

## Ported surface

- The version-resource APIs, language candidate selection, `VerQueryValueA/W`, NE version queries, and `VerLanguageNameA/W` safe Rust interfaces.
- NE `VerQueryValueW` conversion applies Wine's scratch capacity, including successful lookups that return length zero when conversion cannot fit. Four live Wine 11.22 cases cover insufficient, exact, and spare capacity; `kernelbase`'s public query wrapper uses the same conversion logic. Owned results still do not model scratch pointers/writes or last-error state.
- PE `VerQueryValueA` text conversion is limited by root `wLength` minus the value's byte offset, regardless of backing allocation size. A live UTF-8 ACP probe verifies insufficient, exact, spare, and ASCII cases, including successful lookup with length zero on insufficient capacity.
- PE keys use the same ASCII-only case comparison as Wine 11.22's ntdll `_wcsnicmp`, imported by kernelbase. A live 114-lookup oracle covers both directions under startup, process-default and C CRT locales, verifying 24 text payloads and 90 missing keys. Non-ASCII case variants remain distinct; identical non-ASCII and surrogate-pair keys match exactly.
- `VerFindFileA/W` directory-selection and output-size behavior, including filesystem-backed adapters.
- `VerInstallFileA/W` decision flow, version/resource checks, temporary-file handling, LZ copy results, cleanup, and path helpers over the `VersionFileSystem` abstraction. A live Wine 11.22 comparison covers ANSI mismatch temp-name capacity, retained file contents, and `VIFF_FORCEINSTALL` reuse.
- All 16 names in `version.spec`, in source order. Wine `-import` entries are recorded as `Import("kernelbase")`; the two explicit `VerLanguageNameA/W` entries are forwarders to `kernel32`. `-import` means an imported implementation re-exported by this DLL, not an export forwarder.
- Oracle-derived unit/integration cases and live Wine probes for version resources and queries, language selection/names, NE queries, file lookup, LZ copy, and the export table.
- NE resource lookup stops at the matching name without rejecting missing, unvisited entries later in the table. Six live Wine 11.22 comparisons cover first/second matches and both localization flags; visited records, skipped types, and payloads remain bounds-checked.

## Remaining differences

This crate is a behavior model, not a loadable Windows ABI DLL. A separate [`mpf-version-runtime`](../mpf-version-runtime/PORTING.md) crate now provides Windows x86 and x64 DLLs with raw Rust installers and Wine-compatible import thunks/forwarders. Its candidate-versus-builtin Wine comparison currently covers 123 runtime observations on each architecture; it does not remove this model's limitations or complete the Rust ports of native dependencies. This model does not provide raw ABI wrappers or reproduce pointer/heap-failure behavior. ANSI APIs rely on caller-provided conversion rather than the process's `CP_ACP`; `VerFindFile` does not discover process-specific Windows/search paths or reproduce sharing locks; and the portable `mpf-lz32` adapter does not cover every Win32 handle, sharing, and error condition. Malformed block bounds checks deliberately remain stricter than Wine. Keep `coverage/mapping.txt` at `partial` until these differences are addressed and validated.

## Validation evidence

- `cargo test -p mpf-version`
- `cargo test -p mpf-version --test live_query_scratch_oracle -- --ignored --nocapture`
- `cargo test -p mpf-kernelbase --test version_query_scratch`
- `cargo test -p mpf-version --test query_pe_scratch`
- `cargo test -p mpf-version --test query_key_case`
- `cargo test -p mpf-version --test live_query_key_case_oracle -- --ignored --nocapture`
- `cargo test -p mpf-version --test live_query_pe_scratch_oracle -- --ignored --nocapture`
- `cargo test -p mpf-version --test live_resource_edges_oracle -- --ignored --nocapture`
- `cargo test -p mpf-version -- --ignored --nocapture` (live tests)
- `cargo test -p mpf-kernelbase --test live_version_oracle -- --ignored --nocapture` (live export and API comparison)

These results establish the covered cases only; they do not establish complete runtime parity.
