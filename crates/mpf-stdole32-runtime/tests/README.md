# Independent stdole32.tlb runtime oracle

Scope: Linux host, installed Wine **11.22**, x86_64 and i686 PE wrappers. The
source pin is `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. No oracle source
imports the runtime implementation, its resources, or its generator.

## Running

The two live tests are ignored and require `MPF_STDOLE32_RUNTIME_LIVE=1`.
`MPF_STDOLE32_RUNTIME_TARGET` defaults to `x86_64-pc-windows-gnu`; its only other
accepted value is `i686-pc-windows-gnu`. Both use an isolated win64/WoW64 prefix.
Use the bounded offline runner from the repository root, for example:

```sh
python3 target/phase5-runner/run.py 240 stdole32-baseline-x64 \
  MPF_STDOLE32_RUNTIME_LIVE=1 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-stdole32-runtime --test live_runtime_oracle \
  builtin_baseline -- --ignored --nocapture

python3 target/phase5-runner/run.py 240 stdole32-paired-x86 \
  MPF_STDOLE32_RUNTIME_LIVE=1 \
  MPF_STDOLE32_RUNTIME_TARGET=i686-pc-windows-gnu -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-stdole32-runtime --test live_runtime_oracle \
  native_stdole32_matches_wine -- --ignored --nocapture
```

The runner sets `MPF_CARGO` to a direct installed Cargo executable. The paired
test runs the installed baseline **before** invoking the equivalent of
`cargo run --locked --offline --package xtask -- stdole32-tlb --target TARGET`.
Before moving any previous output, `data/archive.rs:archive_previous` requires
canonical repository, target, work, and candidate ancestor directories; it rejects
output symlinks/nonregular files and **every** existing archive path (including
dangling symlinks). A rejected check leaves the output and archive untouched.
Absent output is accepted; a regular previous file is archived byte-for-byte as
`pre-build-stdole32.tlb` in the work directory. The build must then produce a
fresh regular file at:

- x64: `target/stdole32-runtime/stdole32.tlb`
- x86: `target/stdole32-runtime/i686/stdole32.tlb`

The dependency lock is integrated; the build uses **`--locked --offline`**.
No network, downloads, package installation, or automatic toolchain installation
occurs. Cached pinned sources under `target/wine` are required; the six source
SHA256 digests are checked before Wine starts.

Host helper tests run without the live opt-in or Wine execution:

```sh
python3 target/phase5-runner/run.py 90 stdole32-oracle-unit -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  test --locked --offline -p mpf-stdole32-runtime --test live_runtime_oracle
```

Archival helper tests use RAII fixtures under the **real repository `target/`**,
including all fake repositories, escape sentinels, and Unix sockets. They cover
both output architectures, every candidate ancestor, output symlinks/nonregular
files, work/root escapes, target symlinks, preserved archive collisions (with and
without previous output), and accepted empty/binary regular-file bytes. Fixture
cleanup also runs on assertion unwind; no system temporary directory is used.

All child commands use the shared
`mpf-vga-runtime/tests/data/sandbox.rs`: mandatory bwrap, read-only host/source,
only repository `target/` writable, no network, timeouts with kill-after.
Every Wine session explicitly executes wineserver **kill and wait**, even when
the operation or kill fails; Drop is an additional fallback. Each process has
a bounded lifetime. There are no background jobs.

## Successful paired evidence

Both installed-Wine/fresh-native integrated runs passed, including their baseline
and all negative controls:

| Target | Bounded runner log | Observed result |
| --- | --- | --- |
| x86_64 | `target/phase5-runner/stdole32-live-x64-integrated.log` | 6 passed, 0 failed; 25.12s |
| i686 | `target/phase5-runner/stdole32-live-x86-integrated.log` | 6 passed, 0 failed; 23.61s |

Their successful paired artifacts are respectively
`target/stdole32-runtime-live-oracle/paired-5-1797501223819571223/` and
`target/stdole32-runtime-live-oracle/paired-5-1797501224793544209/`. Each contains
**two 163-line stdout traces and two 4-line stderr traces per lane** (builtin and
native), with matching constructed expectations and a passing `paired-summary.txt`.
These two integration results precede archival hardening. After hardening, the
x64 paired test also passed with `--locked --offline`:
`target/phase5-runner/stdole32-live-x64-archive-hardened.log` (1 paired test passed;
13.54s), with artifacts at
`target/stdole32-runtime-live-oracle/paired-12-1797501439039303765/`. Its four main
stdout/stderr pairs again contain exactly 163/4 lines; its previous 6656-byte
candidate was successfully archived before the fresh build. The post-hardening
x86 full suite also passed: `target/phase5-runner/stdole32-final-x86.log`
(13 tests, including both live tests and all 11 helper tests).

The bounded non-live suite passed **11 helper tests** (two live tests ignored):
`target/phase5-runner/stdole32-archive-helpers.log`. Scoped Clippy with
`-D warnings` passed in `target/phase5-runner/stdole32-archive-clippy.log`. All
archival RAII fixtures were removed after the helper run.

## Probe / trace contract

The independent C consumer is compiled with the selected MinGW GCC:
`-std=c11 -Wall -Wextra -Werror`, linked with `-loleaut32 -lole32`.
The consumer import table is checked not to import `stdole32`. It has no build-
time/runtime implementation dependency.

`probe.exe --main ABSOLUTE_WINDOWS_PATH` runs two complete load/unload cycles:

1. Ordinary load (flags zero), second ordinary load with refcount checks, all
   resources and COM, release both references and prove unload.
2. Standalone `LOAD_LIBRARY_AS_DATAFILE`: require a tagged, unregistered handle,
   inspect every resource, free it.
3. Standalone `LOAD_LIBRARY_AS_IMAGE_RESOURCE`: same checks and release.

Each lane runs this entire probe twice in separate processes. All **163 lines**
of each stdout must equal the constructed expectation, then both lanes must
match. The last line is:

```text
complete normal=2 datafile=2 image=2 leaves=18 com=2
```

Successful main stderr is exactly **four** `loaded module: PATH` lines. The
path must match the requested module (Windows case-insensitive identity); only
that validated path is replaced with `<MODULE>` for paired stderr equality.
Builtin paths are exactly `C:\windows\system32\stdole32.tlb` (x64) and
`C:\windows\syswow64\stdole32.tlb` (x86). The native path is the explicit
`Z:\...\candidate\module\stdole32.tlb` inside that run's target-local artifacts.
Normalized main stderr is exactly `loaded module: <MODULE>\n` repeated four times.
There are no addresses to mask. CRLF is converted to LF. No log lines, resource names, metadata rows, or other
diagnostics are dropped. Raw stdout/stderr, invocations, statuses, expectations,
and summaries are retained under `target/stdole32-runtime-live-oracle/`.

`--com PATH` isolates COM observation for the semantic mutation control.
`--wrong-handle PATH` deliberately queries the process EXE rather than the loaded
library. Probe assertion failures exit 90. Success is exit 0. Other failures,
signals, timeouts, unexpected diagnostics, and missing loaded-path reports fail
the harness.

## Independent expectations

`data/model.rs` encodes the IDL's library attributes/documentation and every
member of all six types: **17 variables, 11 functions, 24 parameters**. It
checks names, member IDs, flags, calling/invocation conventions, optional/scode
counts, return descriptors, nested pointer/user-defined descriptors, GUID array
bounds, containing-library identities, and parent library/index/flags. The C
observer also checks repeated `LoadTypeLibEx(REGKIND_NONE)` cache identity and
releases all interfaces, descriptors and BSTRs. It never registers a typelib.

Pinned writer/reader quirks are intentional expectations, not corrections:
record sizes 16/28/24, every record variable offset zero, type vtable sizes
12/28/28, Win32 `SYSKIND` even inside x64, raw LCID 0x409 but API LCID zero,
FIN defaults from `SLTG_DoElem`, and host-pointer-scaled `FUNCDESC.oVft`.
Relevant reader paths are `SLTG_ReadLibBlk`, `SLTG_DoElem`, `SLTG_DoVars`,
`SLTG_DoFuncs`, and `ITypeInfo_GetTypeAttr` in `oleaut32/typelib.c`.

`data/pe.rs` separately audits the no-entry, no-code DLL wrapper, console
subsystem 3/version 6.0, OS 1.0, image version 0.0, all non-resource directories
absent, section bounds/overlap/alignment, named/numeric resource tree and every
leaf identity. It also tests its rejection paths with static mutations on both
the installed and newly built image.

The three neutral-language leaves are:

- named `TYPELIB`, ID 1: 4078 bytes, old **SLTG**, never MSFT;
- named `WINE_REGISTRY`, architecture-specific
  `DLLS/STDOLE32.TLB/{X86_64,I386}-WINDOWS/STD_OLE_V1_T.RES`: 328 bytes;
- numeric `RT_VERSION` (16), ID 1: 900 bytes.

The full registration payload is independently constructed from the library
UUID/helpstring/restricted/version attributes and `widl/register.c`'s layout;
its platform token is **win32 on both architectures**. The full version resource
is independently constructed using the pinned `common.ver`/`ntverp.h.in`
layout/defaults, the module Makefile, and Wine 11.22. Version fields are **not**
normalized. The version is 10.0.19045.5796, with Wine 11.22 product name and the
2026 copyright.

The **full SLTG payload byte comparison** uses independently extracted installed
resource bytes as the reference, separately from the IDL-derived COM semantic
model. It is not presented as an independently reimplemented SLTG serializer.
Both installed wrapper architectures must carry the same Win32 SLTG payload.

### Exactly six padding exceptions

Only SLTG offsets `0xbb3`, `0xbb4`, `0xc93`, `0xc94`, `0xeb3`, `0xeb4` are zeroed
in hex reports and reference comparisons. `write_sltg.c:add_name` rounds selected
names to a 32-byte name-table boundary, writes eight 0xff bytes, copies the
name including its NUL, then clears only the final alignment byte. Two intervening
bytes remain uninitialized after each of `GUID`, `bstrSource`, and `wFlags`.
The audit requires those exact neighboring names, NULs, 0xff headers, and final
cleared bytes. A host test flips **every** byte of a structural SLTG fixture to
prove no other byte can disappear during canonicalization. No whole padding
ranges, block contents, or version build fields are masked.

## Negative / no-fallback controls

Every lane includes:

- native-only loading of an unmarked installed reference (baseline lane), or a
  fresh copy of the candidate (native lane), reproducing the full good trace;
- meaningful SLTG mutation at offset 0xe7: GUID.Data1's VARTYPE UI4 (19) -> I4
  (3). The real COM reader must succeed and change **exactly that semantic row**;
  it must fail the unaltered IDL expectation;
- one changed registration character: normal/datafile/image-resource reports
  must change exactly the six corresponding leaf rows, and nothing else;
- corrupted SLTG signature: the real `LoadTypeLibEx` must return
  `TYPE_E_CANTLOADLIBRARY` (0x80029c4a), and the probe must exit 90;
- wrong HMODULE: resource lookup must fail, rather than substitute a default;
- nonexistent explicit native path: load must fail, never fall back to builtin.

Additionally the builtin lane shuts down the server (kill **and** wait), then
read-only overlays an altered marked reference over the **actual installed Wine
file**, and verifies the altered full trace. This avoids Wine's marked-builtin
copy redirection trap. No installed host file is modified. Candidate mutation
offsets are parsed from the candidate itself, not assumed to match the installed
PE's file layout.
