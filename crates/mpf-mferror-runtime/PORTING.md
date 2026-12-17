# Native `mferror.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/mferror/{Makefile.in,mferror.mc}`, `po/*.po` (49 files),
`tools/wmc/{po.c,mcl.c,mcy.y,write.c,wmc.c}` and `tools/makedep.c`. Pinned
copies live under `target/wine`.

## Contract ported

- No-entry, no-export, no-import resource DLL (`EXTRADLLFLAGS = -Wl,-noentry`).
- One `RT_MESSAGETABLE` (type 11, name 1) in 33 languages, byte-identical to
  Wine's `wmc` output:
  - `mferror.mc`: 101 messages; each text is its source lines, each ended by LF.
  - Translations from every `po/*.po` in sorted (`LINGUAS`) order, looked up
    by msgid: non-fuzzy, non-obsolete, no `msgctxt`, non-empty `msgstr`. A
    language is emitted only when it translates at least one message;
    untranslated messages fall back to English.
  - `en_US` (0x0409) replaces the original ENU table (same content).
  - `output_bin_data` layout: blocks over consecutive IDs, Unicode entries
    (`flags = 1`) padded to 4 bytes.
- Image header: CUI subsystem 6.0, OS version 4.0, entry 0, COFF/DLL
  characteristics `0x2026`/`0x0160` (x64) and `0x2106`/`0x0140` (x86), image
  version 1.0 on x86 only, checksum set.

Not modeled: the builtin's incidental `.rdata` load config, `.buildid` debug
directory and empty `.idata`. No code runs, so there is no Wine diagnostic to
preserve.

## Source-owned inputs

- `mferror.mc`: verbatim pinned copy.
- `translations.tsv`: every selected `msgstr` (po, LANGID, message ID, text).
- `tests/pinned_sources.rs` (opt-in, `MPF_MFERROR_RUNTIME_SOURCES=1`) checks
  the copy, regenerates the TSV from `target/wine/po/*.po` and compares every
  runtime table with the independent derivation in `tests/data/wine_sources.rs`.

## Build

```sh
cargo xtask mferror-dll
cargo xtask mferror-dll --target i686-pc-windows-gnu
```

Outputs: `target/mferror-runtime/mferror.dll` and
`target/mferror-runtime/i686/mferror.dll`. The builder writes a `.res` and
links it with `lld-link /noentry /nodefaultlib`; it validates headers,
directories and every resource leaf before setting Wine's flags and the
checksum. No Rust code is linked into the image.

## Evidence

`tests/live_runtime_oracle.rs` (see [tests/README.md](tests/README.md)) compares
the Wine builtin (`=b`), an unmarked builtin copy loaded as native, and a fresh
candidate (`=n`). The 48-line main trace must equal the one derived from the
pinned sources, including `FormatMessageW` output for all 3,333 messages
(modeled on `RtlFormatMessageEx`: LF becomes CRLF). The 33-line fallback trace
must match the builtin exactly. Paired x64 and i686 runs passed on 2026-12-17.

The portable model in [`mpf-mferror`](../mpf-mferror/src/lib.rs) is neither an
input to this DLL nor its expected output.
