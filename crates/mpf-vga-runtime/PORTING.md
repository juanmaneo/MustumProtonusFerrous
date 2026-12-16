# Native `vga.dll` image

## Status and reference

**Ported for the pinned x86/x64 data-only image contract**, with the Wine 11.22
loader/resource comparisons below. This is not a VGA driver: Wine has no
executable implementation, exports, forwarders or entry point in this module.
The existing `mpf-vga` crate records its build contract; this crate owns the
native resource declaration and runtime oracle, and `xtask/src/vga_dll.rs`
implements the packaging in Rust. No Windows Rust target libraries are needed.

Reference: Wine `wine-11.22`, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. The live harness requires these
individually cached files under `target/wine/` and verifies their SHA-256 hashes:

| Source | SHA-256 |
| --- | --- |
| `dlls/vga/Makefile.in` | `0f4b3fd54daca36dfea5b5ae5af02ed7f6819d24646d8937fd957e8ff6a134f3` |
| `include/common.ver` | `912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0` |
| `tools/makedep.c` | `40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50` |
| `tools/winebuild/main.c` | `c5d0f2863c00c090ae82f417a5670b5c898d71f4e3b78bfbe1d68cee4357c01c` |
| `tools/winebuild/spec32.c` | `63cc882f997f09a4969ba3c0e149b69dcc98b4a79fae6b1e62ad098235b30e84` |

The Makefile sets `MODULE = vga.dll`,
`EXTRADLLFLAGS = -Wb,--data-only -Wl,--subsystem,native`, and
`VER_PRODUCTVERSION = 6,1,7600,16385`. There is no spec or declared source file.
`makedep` nevertheless generates a version resource through `common.ver`.
Hash checks establish agreement with the pinned content, not independent Git
provenance or a complete Wine checkout.

## Native output

```sh
cargo xtask vga-dll
# target/vga-runtime/vga.dll
cargo xtask vga-dll --target i686-pc-windows-gnu
# target/vga-runtime/i686/vga.dll
```

Both outputs are 8,192-byte native-subsystem PE images, not conventional PE
DLLs: `IMAGE_FILE_DLL` is clear. They have OS version 1.0, subsystem version
4.0, zero code and entry-point RVA, no executable sections and empty export,
import, delay-import, TLS and exception directories. Do not add `DllMain`,
`DriverEntry`, `DisableThreadLibraryCalls` or an artificial Rust implementation.
There are no downstream forwarder dependencies or diagnostic paths to port.

`vga.rc` is a source-owned resource declaration, not a copied oracle binary.
It produces exactly `RT_VERSION / 1 / language 0`, with an 868-byte leaf:

- File and product version: `6.1.7600.16385`.
- Description: `Wine vga`; internal/original filename: `vga.dll`.
- Product name: `Wine 11.22`; string table: `040904B0`.
- Translation: English US (`0x0409`), Unicode code page 1200.
- Fixed file type: `VFT_DLL`, even though the PE header has its DLL bit clear.
- Complete strings, fixed fields, ordering, padding and container types are
  checked; the leaf matches both installed Wine architectures byte-for-byte.

The builder compiles the resource with the matching MinGW `windres`, then
links it with `lld-link` without CRT or default libraries. Checked normalization
accounts for Wine wrc versus windres container types/padded lengths, clears the
linker's DLL flag, sets the source's OS version, and recomputes the PE checksum.
It rejects unexpected input layouts before rewriting them, revalidates the
result, then atomically installs the staged output. `--build-std` is rejected:
there is no executable Rust code or target `core` to build.

Build staging, home, temporary and XDG directories live under `target/`.
Tool commands use bounded bubblewrap confinement: read-only host/repository
except `target/`, target-backed `/tmp` and `/dev/shm`, a minimal device view,
masked `/run`, private namespaces, null stdin and a new session. Existing
symlink ancestors and hard-linked output destinations are rejected. This is
not a race-resistant guarantee against a hostile concurrent workspace or
pre-existing outside-file aliases elsewhere in writable `target/`.

## Live oracle and results

See [tests/README.md](tests/README.md) for prerequisites and commands. The
independent C probe is compiled for each architecture. Builtin runs use the
exact installed Wine image in a fresh prefix and `vga=b`; candidate runs build
fresh output, snapshot it, and load its absolute path with `vga=n`, without
fallback. Existing build output is archived before building; failure cannot
silently substitute a stale image.

The tests establish the unusual loader behavior before assuming DLL semantics:
ordinary loading succeeds despite the DLL bit being clear. Repeated ordinary
loads share a handle; datafile loads return distinct tagged handles. Forcing
native-only loading on a Wine-marked builtin fails with error 126. A separate
reference control removes only that marker and confirms native loading.

Independent expectations cover:

- Architecture, native header flags/version, absent code/dependency directories,
  exact resource inventory, and the complete version leaf.
- Ordinary and datafile loads, repeats, retained references, frees and reloads,
  including recorded return/error behavior and absent export names/ordinals.
- Identity and complete version bytes on every first, repeat, retained and
  reloaded handle. Mapped headers/path or complete datafile bytes are compared
  against the requested file, not just its basename.
- Ordinary/datafile resource enumeration, W/A lookup, size/load/lock/free,
  missing types/names, neutral-language fallback and a separate localized
  resource control proving genuine language-not-found errors.
- W/A/Ex version APIs, every fixed/string/translation field, and missing queries.
- Missing-file, resource-less and altered-resource controls. Repeat/reload
  substitution deliberately supplies the altered image and must be rejected
  for byte identity, not simply for an unrelated header mismatch.
- Validator mutation tests and actual cleanup execution despite log-creation
  failure, including `Drop`, using a harmless mock server rather than Wine.

Recorded paired x64/i686 runs on 2026-12-16 passed. Evidence is indexed in
`target/vga-final-validation-20261216/summary.json`; raw paired artifacts are
retained under its `paired-x64-final-02/` and `paired-i686-final/` directories.
There were **52 probe processes**: 44 successful probes and 8 deliberately
rejected substitutions; **64 empty exact-comparison diffs**, **104 lifecycle
identity/full-leaf observations**, and **240 resource-API observations**.
All **8 live kill/wait commands succeeded**. Counts include controls, not 52
independent implementations or proof of every possible loader state.

Final combined host validation for `mpf-vga`, `mpf-vga-runtime`, gameinput,
dsrole and xtask passed **179 tests, 10 opt-in tests ignored**, with strict
Clippy and workspace formatting checks clean. Logs are under
`target/phase5-vga-host-validation-final-20261216/`. The paired live runs
preceded formatting and an equivalent range-check lint fix in the host PE
auditor; the candidate/resource implementation did not change afterward.

## Limits

Completion here covers the source-defined data-only x86/x64 packaging and the
recorded Wine 11.22 loader/resource behavior. It does not claim whole-file
identity: DOS stubs, the Wine builtin marker, linker layout, addresses, debug
material and other noncontract header fields can differ. Native Windows,
other architectures/Wine releases and exhaustive invalid-handle/buffer fuzzing
were not tested. The loader and resource/version APIs remain host dependencies;
these tests do not port them. Phase 5 and the global 100% coverage gate remain
unfinished.
