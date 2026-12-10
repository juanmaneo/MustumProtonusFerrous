# mpf-vdmdbg: Wine 11.22 compatibility limits

This crate models the observable return values and stub-exception metadata of
Wine 11.22's `vdmdbg.dll`. It is not a DOS virtual machine, a debugger backend, or
a binary-compatible replacement DLL.

## Runnable public behavior

| Public API | Behavior |
| --- | --- |
| `vdm_enum_process_wow()` | Returns `0`, matching Wine's unconditional return. |
| `vdm_enum_task_wow()` | Returns `0`, matching Wine's unconditional return. |
| `EXPORTS` and `export_kind(name)` | Describe all 19 exports in Wine's spec; lookup requires an exact, case-sensitive name. |
| The 17 stub-export helpers | Return a `StubException` containing the Wine stub code, noncontinuable flag, two parameters, module name, and export name. |

The enumeration functions do not inspect the host or execute DOS. Returning zero
must not be interpreted as evidence that the host actually has no WOW processes
or tasks. Wine's C functions accept callbacks, caller data, and (for task
enumeration) a process ID, but never invoke the callbacks. This crate omits those
arguments entirely; its public API cannot exercise callback or process-ID ABI
behavior.

The stub helpers return Rust data rather than raising a native exception. They
do not perform the operation named by the export. `ExportKind::Stdcall` records
the spec declaration, not a promise of a `WINAPI` calling convention in Rust.

## Implementation blocker

There is no missing selector/address/VDM-structure implementation to port from
this version of Wine's `vdmdbg` DLL:

- `vdmdbg.c` contains only `VDMEnumProcessWOW` and `VDMEnumTaskWOW`. Both log a
  `stub!` message and unconditionally return zero.
- `vdmdbg.spec` marks the other 17 exports `@ stub`, including `VDMGetPointer`,
  `VDMGetModuleSelector`, `VDMGetSelectorModule`, and
  `VDMGetThreadSelectorEntry`, as well as the context and module/global APIs.
- `include/vdmdbg.h` declares callback types and the three enumeration APIs;
  it supplies no selector or VDM context structure implementation.

The existing crate already models these limits. No new DOS execution,
real-mode address arithmetic, selector resolution, context structures, or
success-returning placeholders have been invented. FreeDOS/DOSBox algorithms
would not establish Wine's missing `vdmdbg` ABI behavior and were not substituted
for it. A meaningful expansion needs an explicitly different compatibility
reference or a separately specified debugger/memory backend.

## Evidence

The following pinned upstream files were inspected directly:

- [Wine 11.22 vdmdbg.c](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/vdmdbg/vdmdbg.c)
- [Wine 11.22 vdmdbg.spec](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/vdmdbg/vdmdbg.spec)
- [Wine 11.22 Makefile.in](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/vdmdbg/Makefile.in)
- [Wine 11.22 vdmdbg.h](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/include/vdmdbg.h)

Targeted reads of `dlls/vdmdbg/tests/Makefile.in` and
`dlls/vdmdbg/tests/vdmdbg.c` at the same tag returned HTTP 404. No upstream test
execution or test vectors from those paths are claimed.

## Public integration tests and validation

`tests/wine_11_22_limits.rs` exercises the existing public API: both zero returns,
the full export table, exact-name lookup and rejection, and all 17 stub helpers.
These tests check compatibility limits, not successful DOS/VDM operations. They
are source-derived assertions, not a new native Wine oracle run.

Run `cargo test -p mpf-vdmdbg --test wine_11_22_limits` from the workspace root.
