# Native `msimsg.dll` port

## Scope and source

**Ported for the pinned x86/x64 no-entry resource-DLL contract**, with the
recorded Wine 11.22 loader/resource evidence below. This is not an installer
implementation: Wine defines no executable code or exports for this module.
The native output is built by Rust packaging code in `xtask/src/msimsg_dll.rs`
from source-owned `msimsg.rc`; no Windows Rust libraries or CRT are required.
The separate [portable model](../mpf-msimsg/PORTING.md) is not used to generate
or validate the native candidate.

Reference: Wine `wine-11.22`, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. The oracle verifies SHA-256 pins
for seven files cached individually under `target/wine/`:

- `dlls/msimsg/Makefile.in` and `msimsg.rc`;
- `tools/makedep.c` and `tools/winegcc/winegcc.c`;
- `tools/wrc/parser.l` and `parser.y`;
- `include/windef.h`.

Exact hashes are recorded in `tests/live_runtime_oracle.rs`. This checks pinned
content, not independent Git provenance or a reproducible build of installed
Wine. The Makefile specifies `MODULE = msimsg.dll`, `-Wl,-noentry`, and
`msimsg.rc`; it declares no spec, C sources or generated version information.

## Resource encoding correction

Wine invokes `wrc -u`. Its lexer converts the ordinary quoted RC string to
Unicode, and its parser emits little-endian WORDs, including the two explicit
NULs, without adding an implicit terminator. The sole built resource is:

| Field | Value |
| --- | --- |
| Type | `RT_RCDATA` (10), not a string table or message table |
| Name | 1703 |
| Language | English US, `0x0409` |
| Size | **268 bytes**, UTF-16LE, no BOM |
| Ending | **Two NUL WORDs**, four zero bytes |
| Placeholder | Literal `[2]`, without substitution |
| SHA-256 | `738e4c0624fb3124c9fbc94e411ed2fe43011fa0314b321b190861763453cd53` |

The source-owned native RC uses an explicit wide literal to preserve those
bytes with MinGW windres. No binary oracle resource is copied. The old portable
model incorrectly treated the source as 134 ANSI bytes; that model and its
full-byte oracle vector were corrected separately. Compiling without Wine's
`-u` reproduces the old, incorrect ANSI result.

## Build and image contract

```sh
cargo xtask msimsg-dll
# target/msimsg-runtime/msimsg.dll
cargo xtask msimsg-dll --target i686-pc-windows-gnu
# target/msimsg-runtime/i686/msimsg.dll
```

Both native outputs are 8,192 bytes. Unlike `vga.dll`, they retain
`IMAGE_FILE_DLL`, use Windows CUI subsystem 3/version 6.0 and OS version 4.0.
The subsystem follows the pinned winegcc default; OS 4.0 is confirmed by the
installed reference images and explicitly selected by this builder. Entry
point, code, exports, executable sections, imported DLLs, TLS and exceptions are
absent. There is exactly one read-only `.rsrc` section and no version resource.

The installed Wine images have a nonzero import-directory entry containing
only null descriptors. The candidate needs no import directory at all. The
oracle distinguishes **no imported DLLs** from a zero import-directory RVA;
it does not demand identical incidental linker layout.

The Rust builder validates the complete `.res` header, type/name/language and
payload before no-entry linking, then validates the PE tree and recalculates
the checksum. `--build-std` is invalid because there is no module code to
compile. Safe staging, atomic output installation, directory/file checks and
bounded minimal-device bubblewrap confinement reuse the resource-image helpers
introduced for VGA; its native-subsystem header normalization is not reused.

All generated state remains under repository `target/`. The host and repository
are read-only to tool subprocesses except that directory, with private
namespaces/network, target-backed `/tmp` and `/dev/shm`, masked `/run`, null
stdin and no host-terminal/device exposure. Path checks are not race-proof
against a hostile concurrently modified workspace or outside-file hard-link
aliases elsewhere in writable `target/`.

## Runtime oracle and recorded validation

See [tests/README.md](tests/README.md) for commands. The independent C probe runs
against byte-verified prefix copies of installed Wine 11.22 and a freshly built,
absolute-path native snapshot. `msimsg=b` and `msimsg=n` select each side without
fallback; the candidate must lack Wine's builtin marker. Prior output is
archived before building, so stale DLLs cannot satisfy a failed build.

Each side is checked against independent expectations before paired comparison:

- Ordinary/datafile load, repeat, retained-reference, free and reload behavior;
  every positive handle has identity and all 268 resource bytes checked.
- No export names/ordinals and exact resource inventory/type/name/language.
- W/A resource lookup, size/load/lock/free, missing types/names/languages,
  localized-resource controls and the deliberate absence of `RT_VERSION`.
- Version APIs reporting no version information, including observed Wine
  return/error behavior, rather than invented version metadata.
- Missing files, absent/altered/localized resources, and wrong repeat/reload
  handles. Substitution controls require their exact expected rejection, not
  merely a nonzero process exit.
- PE/header/import/resource mutations, every payload byte, truncations and the
  old ANSI encoding. Shared cleanup regressions prove both kill and wait are
  attempted despite shutdown-log failures, including `Drop`, using a mock.

Final-source x64/i686 paired runs passed on 2026-12-16. Evidence is indexed in
`target/msimsg-post-review-validation-20261216/validation-summary.json`:
**12 exact paired traces**, **80 positive identity/full-payload observations**,
**32 negative controls** and **4 builtin identity controls**, in **60 probe
processes**. All **8 kill/wait commands across the four new sessions returned
0**. The host integration suite passed 7 tests, rejecting **21,188 mutations**.
Source hashes stayed unchanged during these runs, both candidates matched their
previously validated deterministic hashes, and all seven Wine source pins matched.
The final harness uses the stable `target/msimsg-runtime-live-oracle/` artifact
parent; earlier development/baseline evidence remains separately retained.

Combined host tests for both msimsg crates, both VGA crates, gameinput, dsrole
and xtask passed **204 tests, 13 opt-in tests ignored**, with strict all-target
Clippy and workspace formatting checks clean. Logs are in
`target/phase5-msimsg-host-validation-20261216/`; that combined run preceded the
artifact-parent-only change, which was followed by the host and paired reruns.

## Limits

Completion covers the source-defined x86/x64 resource DLL and the tested Wine
11.22 behavior, not whole-file identity, a native-Windows execution claim or
exhaustive Win32 invalid-handle/buffer conformance. Loader/resource/version APIs
remain host dependencies, not implementations supplied by this module. Cleanup
makes bounded kill-and-wait attempts and reports failures; forced termination
cannot guarantee successful teardown. No global coverage-gate or Phase 5
completion is claimed.
