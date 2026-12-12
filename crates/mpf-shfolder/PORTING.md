# Wine `shfolder.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/shfolder/{Makefile.in,shfolder.spec}` and the pinned Wine `winebuild`
implementation.

## Coverage

- The complete two-entry spec export table: `SHGetFolderPathA` and
  `SHGetFolderPathW`, ordinals 1 and 2, five argument types each, and their
  `shell32` forward targets.
- Name and ordinal resolution for both exports.
- `winebuild --def` output for i386, x86_64, ARM, and AArch64, including i386
  stdcall stack decoration.
- Full DLL Makefile metadata represented by the crate: module and import-library
  names, data-only build flag, description, product version, self-registration
  flag, and source list.
- Live i386 runtime forwarding: both names and ordinals resolve to the same
  addresses as the corresponding `shell32` exports.

The DLL has no hand-written C implementation. The forwarded functions are owned by
`shell32`; their implementation behavior is outside this DLL's scope. The live
oracle confirms the forwarders delegate to those exports rather than duplicating
their behavior.

## Oracle and tests

`cargo test -p mpf-shfolder` checks the Rust model, Wine source/build metadata,
`winebuild --def` output for all four architectures, and a bounded live i386
forwarder probe against Wine 11.22. Probe executables, logs, and Wine state stay
under `target/shfolder-live-oracle/`.
