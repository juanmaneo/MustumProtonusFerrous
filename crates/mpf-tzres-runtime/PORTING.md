# Native `tzres.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/tzres/{Makefile.in,tzres.rc}`, `po/*.po`,
`tools/wrc/{po.c,genres.c,parser.y,parser.l,wrc.c,newstruc.c,utils.c,wrctypes.h}`,
`tools/winebuild/res32.c` and `tools/makedep.c`. Pinned copies live under
`target/wine`.

## Contract ported

- Data-only DLL (`EXTRADLLFLAGS = -Wb,--data-only`): no code, entry point,
  export or import. `kernelbase` reads its strings for time-zone display names
  (`@tzres.dll,-N`).
- 2,795 `RT_STRING` leaves, byte-identical to Wine's `wrc` + `winebuild`
  output: the 426 strings of the single `LANG_ENGLISH, SUBLANG_DEFAULT`
  STRINGTABLE in 21 languages (`0003 0007 0009 000a 000b 000c 0011 0012 0013
  0015 0019 001f 0022 0027 0037 005b 0404 0409 0416 0804 8026`).
- As in `po.c` `translate_resources`, each 16-string block is copied per
  `po/*.po` language (sorted order) and kept only if at least one string is
  translated. Lookups use (msgctxt, msgid); `#msgctxt#CTX#` prefixes are
  stripped from untranslated strings. Non-fuzzy, non-obsolete, non-empty
  `msgstr` only.
- Versions: 1 for `en_US` (0x0409), -1 for other translations, 0 for the
  originals; `winebuild` keeps the higher one, so `en_US` replaces the English
  originals.
- Layout: `stringtable2res` (16 counted UTF-16 strings per block).
- Image header: same as `shdoclc.dll` (CUI subsystem 6.0, OS version 1.0,
  image version 0.0, entry 0, COFF/DLL characteristics `0x202e`/`0x0160` on
  x64 and `0x210e`/`0x0140` on x86, checksum set).

Not modeled: the builtin's `.gnu_debuglink` section. No code runs, so there is
no Wine diagnostic to preserve.

## Source-owned inputs

- `tzres.rc`: verbatim pinned copy.
- `translations.tsv`: every selected `msgstr` used by the rc (po, LANGID,
  msgctxt, msgid, text), 7,804 rows.
- `tests/pinned_sources.rs` (opt-in, `MPF_TZRES_RUNTIME_SOURCES=1`) checks the
  copy, regenerates the TSV from `target/wine/po/*.po` and compares every
  runtime leaf with the independent derivation in `tests/data/wine_sources.rs`.

## Build

```sh
cargo xtask tzres-dll
cargo xtask tzres-dll --target i686-pc-windows-gnu
```

Outputs: `target/tzres-runtime/tzres.dll` and
`target/tzres-runtime/i686/tzres.dll`. The shared data-only builder
(`xtask/src/data_only_dll.rs`, also used by `shdoclc-dll`) writes a `.res`,
links it with `lld-link /noentry /nodefaultlib`, validates the headers,
directories and full resource tree, then sets Wine's stripped flags and the
checksum. No Rust code is linked into the image.

## Evidence

`tests/live_runtime_oracle.rs` (see [tests/README.md](tests/README.md)) compares
the Wine builtin (`=b`), an unmarked builtin copy loaded as native, and a fresh
candidate (`=n`). The 2,809-line main trace must equal the one derived from the
pinned sources. It covers every leaf's size and hash plus the normal and
datafile lifecycles. The 17-line fallback trace (`FindResourceW`/`ExW` over 16
languages for 4 names, `LoadStringW` for 7 IDs) must match the builtin
exactly. Paired x64 and i686 runs passed on 2026-12-17.

The build-contract crate [`mpf-tzres`](../mpf-tzres/src/lib.rs) is neither an
input to this DLL nor its expected output.
