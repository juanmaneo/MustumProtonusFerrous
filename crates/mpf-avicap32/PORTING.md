# Wine avicap32 port status

Reference: Wine 11.22, `dlls/avicap32` (`v4l.c`, `avicap32_main.c`, `unixlib.h`,
`avicap32.spec`). The Wine directory has no `tests/` directory. This Rust crate is a
**partial, headless model**: it covers the decisions and data flow of the DLL, but does not
replace the DLL, its Unix side, or user32/kernel32 calls.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `v4l.c` `get_device_desc` | `/dev/video%u` path, stat, `S_ISCHR`, open `O_RDWR \| O_NONBLOCK`, VIDIOC_QUERYCAP, capture-capability test, close, name/version output | Ported through `V4l2Backend`: stat/open/query/close sequence, status selection, descriptions |
| `v4l.c` `xioctl` | Retry the ioctl while it fails with `EINTR` | `query_capabilities_retrying`: retries only `EINTR` |
| `v4l.c` `v4l_umbstowcs` | Locale conversion of the card and version strings into fixed UTF-16 buffers | ASCII subset only (`convert_device_description`, `format_driver_version`) |
| `v4l.c` version `snprintf` | `"%s v%u.%u.%u"` from the driver field and packed version | `format_driver_version`, cut to 31 bytes |
| `v4l.c` non-V4L2 build | Returns `STATUS_NOT_IMPLEMENTED` | `get_device_desc_without_v4l2` returns `DeviceError::NotImplemented` |
| `avicap32_main.c` `capGetDriverDescriptionW` | Calls the Unix dispatch, then `lstrcpynW` for name and version | `cap_get_driver_description_w` with `copy_wide_c_string` |
| `avicap32_main.c` `capGetDriverDescriptionA` | Calls W with `CAP_DESC_MAX` buffers, then `WideCharToMultiByte(CP_ACP)` for each output | `cap_get_driver_description_a`; conversion results are ignored as in Wine |
| `avicap32_main.c` `capCreateCaptureWindowW` | `CreateWindowW("wine_avicap_class", name, ..., NULL menu, avicap_instance, NULL)` | `cap_create_capture_window_w`; ID accepted but unused |
| `avicap32_main.c` `capCreateCaptureWindowA` | `RtlCreateUnicodeStringFromAsciiz`, then W delegation; NULL name stays NULL | `cap_create_capture_window_a`; non-ASCII names rejected |
| `avicap32_main.c` `avicap_wndproc` | Forwards every message to `DefWindowProcW`; FIXME for `WM_CAP_START..=WM_CAP_END` | `avicap_wndproc` returns the result and an `unhandled_capture` flag |
| `avicap32_main.c` class registration | `wine_avicap_class`, arrow cursor, `COLOR_BTNFACE+1` background, tolerates `ERROR_CLASS_ALREADY_EXISTS` | `AVICAP_WINDOW_CLASS`, `check_class_registration` |
| `avicap32_main.c` class unregistration | Tolerates `ERROR_CLASS_DOES_NOT_EXIST` | `check_class_unregistration` |
| `avicap32_main.c` `DllMain` | Attach: `DisableThreadLibraryCalls`, `__wine_init_unix_call`, register, then store the instance. Detach: unregister unless `reserved` | `AvicapModule::dll_main`, with `ModuleHost` for the first two calls |
| `avicap32.spec` | Four stdcall exports with argument lists | `EXPORTS` metadata only; no native ABI |
| `unixlib.h` | `CAP_DESC_MAX`, `get_device_desc_params`, dispatch enum | `CAP_DESC_MAX`; the struct and dispatch tables are plumbing (see limitations) |

Not ported: `__wine_unix_call_funcs` and the WOW64 table, the `get_device_desc_params` ABI
layout, Wine trace/warn/error output, and any native V4L2, Win32, or loader call. No
behavior is inferred from the export names.

## Portable-model boundaries

- `V4l2Backend` splits Wine's file and ioctl work into `node_kind` (stat and `S_ISCHR`),
  `open`, `query_capabilities` (one VIDIOC_QUERYCAP call returning `Errno`), and `close`.
  Only `EINTR` is retried, as in `xioctl`. A descriptor is closed on every path after a
  successful open, including a failed query and a non-capture device.
- Device-node selection, stat/open/query status selection, and the capture test are in the
  crate; the host provides only the syscalls. The capture test follows Wine: when
  `V4L2_CAP_DEVICE_CAPS` is set, `device_caps` decides, otherwise `capabilities` does.
- Name and version text is ASCII only. A non-ASCII name or version returns
  `DeviceError::NonAsciiText`, because Wine's `ntdll_umbstowcs` conversion depends on the
  Unix code page and is not modeled.
- Output counts follow `lstrcpynW` (for W) and `WideCharToMultiByte` (for A) semantics.
  Wine's signed counts are reinterpreted as unsigned, and every copy is additionally bounded
  by the Rust slice length. A failed description query leaves both caller buffers unchanged.
- `WindowHost` is the user32 boundary. `create_window` receives a `CaptureWindowRequest` with
  the class name, optional UTF-16 window name, style, geometry, parent, and instance. The
  host terminates the name when bridging to a C API. `None` means a NULL pointer, not an
  empty string.
- Window creation for a non-ASCII name returns `WindowError::NonAsciiName` before calling the
  host. The ANSI-to-wide conversion is only the ASCII subset of
  `RtlCreateUnicodeStringFromAsciiz`.
- `ModuleHost` receives `disable_thread_library_calls` and `init_unix_call` in attach order
  before the class is registered. Registration passes instance zero, because Wine's
  `avicap_instance` is still zero at that point; the instance is stored only afterwards. The
  host must apply user32's substitution of the main executable instance for zero. The crate
  does not substitute it.
- Registration and unregistration errors other than the tolerated ones are recorded in
  `class_errors()`, not logged. `dll_main` always returns `true`, as Wine does.
- The FIXME is modeled as the boolean `unhandled_capture`, not as log text. Every message is
  still forwarded to `def_window_proc`.
- `DeviceError`, `WideToAnsiError`, `ClassError`, and `WindowError` are typed. They replace
  NTSTATUS and BOOL results for the modeled paths. They do not carry Wine's log strings.

## Tests and sources

Check modules inside the crate exercise the public API with fakes:
`device_checks.rs` (scripted `V4l2Backend`), `window_checks.rs`, and `dllmain_checks.rs`
(`RecordingHost`, from `test_host.rs`, which records the call order). `oracle_checks.rs`
holds 24 expectations for the version format and capture test, derived from `v4l.c`.
`edge_checks.rs` holds boundary cases. The expectations were checked against
`tests/oracle/v4l_format_oracle.c`, a C harness built with
`gcc -Wall -Wextra -fsanitize=address,undefined` that copies the `v4l.c` statements
verbatim. Its run output matches all 24 rows.

The ported tests were written and run in the same working session as the
implementation. They were not each observed failing against a stub first, so the
red-before-green ordering in the workspace rules is not documented for this crate.

Wine provides no `tests/` directory for avicap32, so there are no Wine test cases to seed
or cite. The only differential reference is the local C harness.

## Limitations

- Non-ASCII device names, versions, window names, and CP_ACP conversion are unsupported
  (`NonAsciiText`, `NonAsciiName`, `WideToAnsiError::NonAscii`).
- Wine's `v4l_umbstowcs` is passed `ret` from `snprintf` as its source length. When the
  formatted version exceeds 31 bytes, `ret` can exceed the buffer, which is an
  out-of-bounds read in C. The port caps it at the 31-byte buffer. The C harness row V9
  confirms `ret` is 47 in that case.
- The unterminated `card` read (`strlen(caps.card)` on a 32-byte field) is also bounded
  here. The port treats a missing NUL as the end of the array.
- Non-V4L2 builds: only the `STATUS_NOT_IMPLEMENTED` result is modeled
  (`get_device_desc_without_v4l2`). The legacy-header branch without
  `V4L2_CAP_DEVICE_CAPS` is not modeled separately; the capture test always uses the
  DEVICE_CAPS form.
- `wide_to_ansi` with an empty source slice or a negative count returns `InvalidParameter`.
  This is a model approximation: avicap32's own A wrapper always passes a 32-unit buffer,
  so the path is reachable only by calling `wide_to_ansi` directly. A window name of `None`
  (NULL) and `Some(&[])` (empty) are kept distinct.
- The `ERR` message for a failed query with errno 515 (a webcam-driver quirk) is not
  modeled; the result is `QueryFailed`.
- The Unix dispatch table, the WOW64 table, and the `get_device_desc_params` struct are
  not modeled. The only dispatch entry is `get_device_desc`.
- The host must provide the real stat/open/ioctl/close syscalls, CreateWindowW,
  RegisterClassExW, UnregisterClassW, DefWindowProcW, LoadCursorW,
  DisableThreadLibraryCalls, and `__wine_init_unix_call`.
- Window message and class errors are returned as values; no logging or thread model is
  added.
