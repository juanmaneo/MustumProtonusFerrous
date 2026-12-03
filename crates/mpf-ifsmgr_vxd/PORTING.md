# Wine ifsmgr.vxd port status

Reference: Wine 11.22, `dlls/ifsmgr.vxd` (`ifsmgr.c`, `ifsmgr.vxd.spec`, `Makefile.in`).
The DLL is a single 152-line file with one real export, `DeviceIoControl`. It has no
`tests/` directory in the Wine tree. This crate is a **headless model of that one
dispatch path**, not a VxD loader or a 16-bit interrupt host.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `ifsmgr.c` `IFSMGR_DeviceIoControl`, `IFS_IOCTL_21` / `IFS_IOCTL_2F` (100 / 101) | Convert the request to a context, call interrupt `0x21` or `0x2f`, convert the context back, return `TRUE` | `device_io_control`, `device_io_control_into`; the interrupt call is an injected closure |
| `ifsmgr.c` `win32apieq_2_CONTEXT` | Zero a `CONTEXT`, set `CONTEXT_INTEGER \| CONTEXT_CONTROL`, copy `eax`..`ebp`; `proid`, `error`, `pad` ignored | `request_to_context` |
| `ifsmgr.c` `CONTEXT_2_win32apieq` | Zero the output request, copy `eax`..`ebp` back; `proid`, `error`, `pad` left zero | `context_to_request` |
| `ifsmgr.c` `struct win32apireq` | Eight `unsigned long` words then two `unsigned short` words (36 bytes) read from `lpvInBuffer` and written to `lpvOutBuffer` | `Win32ApiRequest` (`repr(C)`), `to_le_bytes` / `from_le_bytes` (little-endian i386 image) |
| `ifsmgr.c` `IFS_IOCTL_GET_RES`, `IFS_IOCTL_GET_NETPRO_NAME_A`, default | `FIXME` and return `FALSE` without writing the output | `None` / `false`; the output is left unchanged |
| `ifsmgr.c` `TRACE` / `FIXME` calls | Diagnostic logging | Not ported (no logging channel in the model) |
| `ifsmgr.vxd.spec` | `@ stdcall DeviceIoControl(long ptr long ptr long ptr ptr)` | `EXPORTS` names only; the seven-argument ABI is not modeled |
| `Makefile.in` | `WIN16_ARCH` build, imports `kernel` | Not applicable |

No behavior is inferred from the export name. `ifsmgr.c`'s own NOTES say the IFS_IOCTL_21
and IFS_IOCTL_2F handling is a guess based on the Windows 95 DDK; this port reproduces the
code as written and does not claim it matches the real IFS manager.

## Portable-model boundaries

- **Interrupt handler.** `__wine_call_int_handler16` is declared in `ifsmgr.c` but defined in
  `dlls/krnl386.exe16/interrupts.c`. It is injected as `FnOnce(u8, &mut InterruptContext)`.
  The portable context carries the context flags and the eight register fields only. Wine
  passes a full `CONTEXT` (segments, `Eip`, `EFlags`, `Esp`, extended state), which
  `win32apieq_2_CONTEXT` zeroes before setting the register fields. Handler effects on those fields are not observable through the caller's
  request, so they are not modeled.
- **Buffer parameters.** Wine never reads or checks `cbInBuffer` or `cbOutBuffer`. Input and
  output are typed `Win32ApiRequest` values, so no length check is added (none exists in Wine).
  `lpcbBytesReturned` is never written by the C code and is not modeled. `lpOverlapped` is
  unused and is not modeled.
- **Null or invalid pointers.** Wine dereferences `lpvInBuffer` and `lpvOutBuffer`
  unconditionally for codes 100 and 101, so a null pointer is undefined behavior there. Rust
  references cannot be null, so the case is not representable and no error is invented.
- **In-place use.** The C code converts the input before writing the output, so one buffer
  can serve as both. Rust borrows forbid aliasing, so the caller copies the request first.
  The test `in_place_control_reads_the_request_before_writing_the_result` pins that outcome.
- **Win32 ABI.** `stdcall`, the `BOOL` return, and the Win16 calling convention are not
  modeled. The result is `bool` or `Option<Win32ApiRequest>`.
- **Output on success** is the full request image: `proid`, `error`, and `pad` read back as zero.
- **Byte image.** The 36-byte encoding is little-endian, as on i386. `from_le_bytes` takes a
  `&[u8; 36]` so the length is fixed by the type.

## Tests and sources

- `src/source_checks.rs` holds unit tests derived from `ifsmgr.c` and `ifsmgr.vxd.spec`
  (export name, struct size, the two conversions, dispatch, failure paths).
- `tests/device_io_control.rs` holds public-API tests written before the byte-image methods
  existed (the first run failed to compile with `E0599`). They cover the C field offsets via
  `offset_of!`, the little-endian image, a control call on a decoded image, the in-place
  aliasing order, and the unchanged output on an unsupported code.
- The Wine tree has no `tests/` directory for this DLL, so no conformance cases were seeded
  and no differential C run was made.
