# Wine `sfc.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/sfc/{sfc.spec,Makefile.in}` and Wine's `winebuild` export-generation rules.

## Coverage

- The complete 16-entry forwarder table, source order, explicit and automatic
  ordinals, named and ordinal-only exports, and exact `sfc_os` link targets.
- Name lookup and the sorted PE name-pointer table/hints.
- i386 stdcall argument-byte counts derived from spec signatures.
- The complete Makefile module, import-library, no-entry, and source-list metadata.
- The generated `.def` output for i386, x86_64, ARM, and AArch64.
- Exact x86-64 PE export ordinals, names, forwarder strings, and name-table hints.
- Live i386 name/ordinal lookups, including ordinal-only entries, resolved to the
  expected `sfc_os` symbols.

`sfc.dll` has no C sources or entry point. Its entire behavior is forwarding; the
forwarded implementations belong to `sfc_os` and are not reimplemented here.

## Oracle and tests

`cargo test -p mpf-sfc` checks the pinned Wine spec/Makefile, all four
`winebuild --def` outputs, the built Wine PE fixture, stack-byte calculations, and
a bounded live i386 forwarding probe against Wine 11.22. The live probe and Wine
state remain under `target/sfc-live-oracle/`.
