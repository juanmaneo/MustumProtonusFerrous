# Native `wlanui.dll` (x86/x64)

Reference: Wine **11.22**, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/wlanui/{Makefile.in,wlanui.spec}`, `libs/winecrt0/{dll_main.c,stub.c}`,
`tools/winebuild/import.c`, `dlls/ntdll/loader.c`,
`dlls/ntdll/unix/{loadorder.c,loader.c,virtual.c}` and `server/mapping.c`.
The [independent oracle](tests/README.md) checks these ten cached source
hashes and exact Makefile/spec text, including `-Wb,--prefer-native`.

## Contract ported

This is **Wine-stub compatibility, not Wi-Fi UI or a COM server**. Upstream
has no module C sources, resources or logger. The [runtime](src/lib.rs) and
[definitions](wlanui.def) expose six public, nonforwarded, unknown-signature
executable stubs:

| Ordinal | Export |
| --- | --- |
| 1 | `DllGetClassObject` |
| 2 | `WLFreeProfile` |
| 3 | `WLFreeProfileXml` |
| 4 | `WLInvokeProfileUI` |
| 5 | `WLInvokeProfileUIFromXMLFile` |
| 6 | `WlanUIEditProfile` |

Each calls native `RaiseException(0x80000100, 1, 2, args)`: noncontinuable
`EXCEPTION_WINE_STUB`, exactly two `ULONG_PTR` parameters pointing to
persistent NUL-terminated `"wlanui.dll"` and the exact export name. If it
returns, the stub retries with stable argument-array/string pointers and
rereads the IAT slot. It never returns or invents x86 argument cleanup.
Naked x64 assembly reserves 56 bytes with SEH unwind metadata; x86 uses
call/pop-relative module/function/IAT addresses and volatile scratch registers.

The nonexported default `BOOL WINAPI(HINSTANCE, DWORD, void *)` entry calls
`DisableThreadLibraryCalls` once only for reason exactly 1 (process attach),
with the unchanged instance. Its result and the reserved pointer are ignored;
every reason returns exactly TRUE (1). The [portable model](../mpf-wlanui/src/lib.rs)
describes exports/exception records, not native ABI/SEH, entry or loader policy.

## Image and prefer-native semantics

An unmarked **ordinary DLL**, not wmilib driver packaging: section/file
alignment **4096/512**, console subsystem 6.0, OS 4.0, PE DLL bit and nonzero
executable entry. No resources, allocator, logger, TLS or CRT initialization.
The dependency-free `no_std` staticlib's panic fallback is `ud2`, not a stub
exception. Imports are exactly kernel32 `DisableThreadLibraryCalls` and
`RaiseException`; OS loader/SEH remain dependencies.

Wine's `--prefer-native` extension is `DllCharacteristics` **0x10**, at
`e_lfanew + 0x5e` on both architectures, independent of the builtin marker.
The [builder](../../xtask/src/wlanui_dll.rs) fully validates the fresh unmarked
link with the bit clear **before mutation**, ORs only that bit, updates an
existing nonzero PE checksum (leaves zero zero), then validates the full final
contract again before exclusive staging/atomic installation. Other flags,
code and payload bytes are preserved; builtin/placeholder markers are rejected.
Tests reject malformed headers/imports/stubs/unwind data before changing bytes.

**Default selection consults the builtin competitor's bit, not the native
candidate's bit.** With both present in the tested system-directory setup,
builtin bit set selects native; clear selects builtin. The native candidate
still carries the source flag for image fidelity, but toggling it in all live
policy combinations is a **negative control**, not a native-selection switch.
Explicit overrides take precedence. See the [24-case policy oracle](tests/README.md#real-loader-policy).

## Offline build

From `/home/neo/dev/mustum`, use the existing bounded target-only runner:

```sh
python3 -B target/phase5-runner/run.py 420 wlanui-doc-build-x64 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- wlanui-dll
python3 -B target/phase5-runner/run.py 420 wlanui-doc-build-x86 -- \
  /home/neo/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo \
  run --locked --offline -p xtask -- wlanui-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/wlanui-runtime/wlanui.dll` and
`target/wlanui-runtime/i686/wlanui.dll`. Packages, lockfiles, caches,
HOME/XDG/temp and staging stay in those lanes. The runner supplies direct
installed tools/seeded offline Cargo state, read-only host/source, no network
or automatic installation. Requires Rust with naked assembly, matching MinGW
GCC/import libraries and timeout; x64 needs installed Windows GNU `core`.

x86 `--build-std` uses installed Rust `library/core` and `library/vendor`,
subprocess-only `RUSTC_BOOTSTRAP=1`, `-Z build-std=core` and installed-vendor
replacement: no downloads, installed-source or workspace-lockfile edits.
Standalone builds may omit it if x86 target core is installed. The paired
oracle requires `MPF_WLANUI_RUNTIME_BUILD_STD=1` on x86 and rejects it on x64;
see [reproduction/confinement](tests/README.md#running).

## Evidence and limits

Both inspected `target/phase5-runner/wlanui-live-x64-integrated.log` and
`wlanui-live-x86-integrated.log` report **17 passed**: baseline, paired and
15 helpers. Both API lanes repeat **2946 stdout lines** and **38 x64 /
75 WoW64 stderr lines**, including the verified path. Each policy lane also
passes all **24 real competition cases**, with mapped marker **and** raw
file-derived fingerprint proof, not pathname alone. Live suites were not
rerun for this documentation edit; see [oracle details](tests/README.md).

Focused runtime/xtask tests, strict Clippy and changed-file formatting passed.
The separate existing `compare_all::tests::watch_loops_until_the_setup_breaks`
check timed out at 600 seconds (exit 124), recorded in
`target/phase5-runner/wlanui-final-watch.log`. It was not rerun with a longer
limit or changed as part of this DLL port; the broader validation gate is not
claimed green.

The portable legacy live test remains unchanged and unrun; absent
`target/oracle` prerequisites are not an observed failure. This ports only
the pinned source-defined stub/entry/image contract and verifies Wine policy,
not WLAN/COM functionality or native Windows execution. **Phase 5 remains
incomplete; global coverage and workspace-wide validation are not claimed.**
