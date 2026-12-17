# Native `shdoclc.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/shdoclc/{Makefile.in,shdoclc.rc,shdoclc.h,ERROR.HTM}`,
`include/mshtmcid.h`, `po/*.po` (49 files),
`tools/wrc/{po.c,genres.c,parser.y,parser.l,wrc.c,newstruc.c,utils.c,wrctypes.h}`,
`tools/winebuild/res32.c` and `tools/makedep.c`. Pinned copies live under
`target/wine`.

## Contract ported

- Data-only DLL (`EXTRADLLFLAGS = -Wb,--data-only`): no code, entry point,
  export or import.
- 118 resource leaves, byte-identical to Wine's `wrc` + `winebuild` output:
  - `RT_MENU` 24641 (`IDR_BROWSE_CONTEXT_MENU`, 12 popups, 168 items) in 48
    languages.
  - `RT_STRING` blocks 139 (ID 2213) in 35 languages and 526 (IDs 8403/8404)
    in 34 languages.
  - `RT_HTML` named `ERROR.HTM`, 0x0409, the raw 452-byte file.
- As in `po.c` `translate_resources`, each menu and 16-string block is copied
  per `po/*.po` language (sorted order) and kept only if at least one string
  is translated. Lookups use (msgctxt, msgid); `#msgctxt#CTX#` prefixes are
  stripped from untranslated strings. Non-fuzzy, non-obsolete, non-empty
  `msgstr` only.
- Versions: 1 for `en_US` (0x0409), -1 for other translations, 0 for the
  originals; `winebuild` keeps the higher one, so `en_US` replaces the English
  originals.
- Layout: `menu2res` (normal `MENU`, `MF_END` on the last item of each level),
  `stringtable2res` (16 counted UTF-16 strings per block).
- Image header: CUI subsystem 6.0, OS version 1.0, image version 0.0, entry 0,
  COFF/DLL characteristics `0x202e`/`0x0160` (x64) and `0x210e`/`0x0140` (x86),
  checksum set.

Not modeled: the builtin's `.gnu_debuglink` section. No code runs, so there is
no Wine diagnostic to preserve.

## Source-owned inputs

- `shdoclc.rc`, `shdoclc.h`, `mshtmcid.h`, `ERROR.HTM`: verbatim pinned copies.
- `translations.tsv`: every selected `msgstr` used by the rc (po, LANGID,
  msgctxt, msgid, text).
- `tests/pinned_sources.rs` (opt-in, `MPF_SHDOCLC_RUNTIME_SOURCES=1`) checks
  the copies, regenerates the TSV from `target/wine/po/*.po` and compares all
  118 runtime leaves with the independent derivation in
  `tests/data/wine_sources.rs`.

## Build

```sh
cargo xtask shdoclc-dll
cargo xtask shdoclc-dll --target i686-pc-windows-gnu
```

Outputs: `target/shdoclc-runtime/shdoclc.dll` and
`target/shdoclc-runtime/i686/shdoclc.dll`. The builder writes a `.res` and
links it with `lld-link /noentry /nodefaultlib`. Before setting Wine's
stripped flags and the checksum, it validates the headers, the directories and
the full resource tree, including the named entry. No Rust code is linked into
the image.

## Evidence

`tests/live_runtime_oracle.rs` (see [tests/README.md](tests/README.md)) compares
the Wine builtin (`=b`), an unmarked builtin copy loaded as native, and a fresh
candidate (`=n`). The 132-line main trace must equal the one derived from the
pinned sources. It covers every leaf's size and hash plus the normal and
datafile lifecycles. The 18-line fallback trace (`FindResourceW`/`ExW` over 16
languages, case-insensitive name lookup, `LoadStringW`) and the 49-line
`LoadMenuIndirectW` walk must match the builtin exactly. Paired x64 and i686
runs passed on 2026-12-17.

The portable model in [`mpf-shdoclc`](../mpf-shdoclc/src/lib.rs) is neither an
input to this DLL nor its expected output.
