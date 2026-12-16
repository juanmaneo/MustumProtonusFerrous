# `msimsg` portable resource model

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
The relevant sources are available under `target/wine`.

The separate [native resource DLL](../mpf-msimsg-runtime/PORTING.md) now supplies
loadable x86/x64 artifacts and an independent Wine loader/resource oracle.
It does not use this model as either implementation input or expected output;
the evidence below concerns this model's source/build encoding correction.

## Ported surface

`dlls/msimsg/Makefile.in` builds a resource-only `msimsg.dll` with
`-Wl,-noentry`; there are no C entry points or exports to model. This crate
models its sole resource: type `RT_RCDATA` (10), name 1703, language `0x0409`
(`LANG_ENGLISH` / `SUBLANG_DEFAULT`). The language constants and `MAKELANGID`
bit packing are unchanged.

`REBOOT_PROMPT` is the source text as a Rust string, without the two explicit
`\0` escapes in `dlls/msimsg/msimsg.rc:23`. It preserves the literal `[2]`;
this DLL does not substitute installer properties. `reboot_prompt_rcdata()`
and `reboot_prompt_resource().data` represent the **built bytes**, not the
UTF-8/ASCII bytes of that Rust string.

## Source text versus build transformation

The RC literal has no `L` prefix, but that does **not** make the built payload
ANSI. The pinned build and compiler implement the following transformation:

- `tools/makedep.c:3193` generates the resource compilation command with `wrc -u`.
- `tools/wrc/wrc.c:370-371` makes `-u` set `utf8_input`.
- `tools/wrc/parser.l:121` selects `CP_UTF8`; lines 618-641 convert the buffered
  string, including its two explicit NULs, to Unicode before storing it.
- `tools/wrc/parser.y:2205-2226` writes each Unicode word in little-endian order
  and uses the explicit string length, without adding an implicit terminator.

The result is **268 bytes**: 132 UTF-16 text words followed by **two NUL
words** (four zero bytes), with no BOM. The placeholder starts at word offset
67 / byte offset 134. The final period is the word at bytes 262-263, and the
explicit NUL words occupy bytes 264-267.

The previous implementation and 15-row oracle vector incorrectly modeled
134 ANSI bytes (132 text bytes and two zero bytes). That vector describes a
standalone compilation **without `-u`**, not Wine's actual build. The old
comments' wrc 11.19 / sanitized `.res` parser provenance did not establish
agreement with the built DLL; those historical sanitizer claims have not
been rerun as part of this correction.

## Evidence and validation boundary

Using installed **wrc 11.22**, the verbatim pinned RC file was compiled both
with `-u` and without it, with artifacts confined to
`target/msimsg-portable-validation/`. The `-u` output's sole nonempty resource
matches static PE resource-directory extraction from both installed images:

- `/usr/lib/wine/i386-windows/msimsg.dll`
- `/usr/lib/wine/x86_64-windows/msimsg.dll`

Each image has exactly one resource, type/name/language `10/1703/0409`, size
268 bytes, with payload SHA-256
`738e4c0624fb3124c9fbc94e411ed2fe43011fa0314b321b190861763453cd53`.
Compiling without `-u` instead produces the old 134-byte payload (SHA-256
`281d08ff63afd54e030e2dfdfd3ef038aecb3eb450d2b6fd41f9ba55f117de93`).

`src/oracle_checks.rs` records the full corrected built-byte vector plus the
resource identifiers, source text, offsets, and terminators. The edge tests
decode little-endian words and check exactly two terminal NUL words, avoiding
confusion with the zero high byte of each ASCII text word. Tests have no
external runtime or fixture dependency.

This is a source/build and **static installed-image** comparison, not a live
Wine oracle. There is no observed payload mismatch between the pinned build
transformation and either installed architecture. No Wine process was run;
resource loader API behavior, native DLL packaging, and runtime/drop-in
compatibility are not established here. PE/`.res` container layout and loader
implementation remain outside this portable model.
