# Wine xinputuap port status

Reference: Wine 11.22, `dlls/xinputuap`. `Makefile.in` sets `PARENTSRC = ../xinput1_3`, so the
implementation is `dlls/xinput1_3/main.c` (1218 lines) compiled under the `xinputuap.dll` name
with the 8-entry ordinal table in `dlls/xinputuap/xinputuap.spec`. This is not a stub-only DLL.

Status: **partial**. The crate is a headless model of the controller table, HID input mapping,
and XInput entry-point validation. It is not a Win32 DLL replacement: HID enumeration, registry
access, overlapped I/O and the update thread are not modeled. Coverage of the crate's own code
is 100% (regions, functions and lines).

## Inventory

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `xinputuap.spec` | 8 ordinal exports, kinds (`stdcall`, `stdcall -private`, `stub`), module name | `exports.rs`: `EXPORTS`, `find_by_name`, `find_by_ordinal`, `MODULE_NAME`; checked by `exports_match_spec` |
| `main.c` `XInputGetAudioDeviceIds` (ordinal 3, `stub`) | Raises `__wine_spec_unimplemented_stub` | `stub.rs`: `xinput_get_audio_device_ids`, `wine_spec_unimplemented_stub`; stub record test |
| `main.c` `XInputEnable` | Enables/disables every slot that has a device | `ControllerTable::set_enabled` (no `SetupDi`/Win32 side effects) |
| `main.c` `XInputSetState` | Index check, then `HID_set_state` on connected slots; stores vibration | `validate_set_state_index`, `ControllerTable::set_state` |
| `main.c` `xinput_get_state` / `XInputGetState` | Index and NULL checks, connection check, `set_current_state`, guide-button masking | `validate_state_call`, `ControllerTable::get_state`, `mask_guide_button` |
| `main.c` `XInputGetKeystroke` | Index check (`XUSER_INDEX_ANY` allowed), edge polling per slot | `validate_keystroke_index`, `KeystrokeTracker`, `ControllerTable::keystroke` |
| `main.c` `check_for_keystroke`, `check_joystick_keystroke`, `js_vk_offs`, `joystick_state`, `trigger_is_on` | Button, trigger and 8-way thumbstick edges and `VK_PAD_*` mapping | `keystroke.rs` (`poll`, `poll_any`, `VK_PAD_*`, thresholds 30 and 20000) |
| `main.c` `XInputGetCapabilities` / `XInputGetCapabilitiesEx` | Index check, connection check, `XINPUT_FLAG_GAMEPAD` subtype check, caps from the device | `check_capabilities_args`, `ControllerTable::capabilities`, `capabilities_from_device` |
| `main.c` `XInputGetBatteryInformation` | Index check; connected pads return `ERROR_NOT_SUPPORTED`, otherwise `ERROR_DEVICE_NOT_CONNECTED` | `get_battery_information`, `ControllerTable::battery_information` |
| `main.c` `controller_check_caps` | Maps HID value/button caps to the XInput capability flags | `capabilities_from_device`, `HidDevice`, `AxisCaps`, `Axes` |
| `main.c` `read_controller_state`, `sign_extend`, `scale_value` | Raw HID reading to gamepad state (buttons, hat, triggers, thumbsticks) | `gamepad_from_report`, `sign_extend`, `scale_value`, `ControllerTable::apply_report` |
| `kernelbase/main.c` `MulDiv` | 64-bit product, round-half-away division, `-1` on overflow | `mul_div` |
| `main.c` `HID_set_state`, `controller_enable`, `controller_disable`, `controller_destroy` | Output reports on rumble change, one zero report on disable/remove, packet counter | `OutputReport`, `ControllerTable` (`set_enabled`, `remove_device`, `take_output_reports`) |
| `main.c` `set_current_state` / `get_current_state` | Last reported state per user index | Per-slot state inside `ControllerTable` |
| `main.c` `registry` device override check (`device_is_overridden`) | Disables a device from the app or default registry key | `registry_disables_device` |
| `main.c` read-error handling in `read_controller_state` | Removes the device on removed/handle errors, keeps it otherwise | `ReadFailure::from_win32`, `ControllerTable::read_failed`, `ControllerTable::io_failed` |
| `main.c` `DllMain` / `start_update_thread` / devnotify window | Process setup, background thread, device arrival | Not ported |

## Portable-model boundaries

- Entry points return `u32` codes, matching XInput's `DWORD` ABI (`ERROR_SUCCESS`, `ERROR_EMPTY`,
  `ERROR_DEVICE_NOT_CONNECTED`, `ERROR_BAD_ARGUMENTS`, `ERROR_NOT_SUPPORTED`). Fallible helpers
  use typed errors only where a new error case is introduced (`ReadFailure`).
- The controller table takes HID devices as values (`HidDevice`) and reports as `HidInputReport`.
  Output is a list of logical `OutputReport` values (per-slot motor speeds), not HID bytes.
  The HID report byte layout is not modeled.
- `add_device` takes a path string and a device description. There is no `SetupDi` enumeration,
  `CreateFile`, or `HidD_*` call.
- `KeystrokeTracker` and `ControllerTable::keystroke` return the keystroke as a value. Wine writes
  through an output pointer.
- `XINPUT_BATTERY_INFORMATION` is not filled in: only the return code is modeled.
- XInput index arguments are `u32`. Indices from `XUSER_MAX_COUNT` upward are rejected.
- `XInputGetAudioDeviceIds` is an explicit stub record, as in Wine.
- Arithmetic in `scale_value` and `mul_div` uses defined wrapping/64-bit behavior where C is
  undefined behavior (see discrepancies).

## Tests and sources

- `tests/conformance_xinput1_3.rs`: cases seeded from `dlls/xinput1_3/tests/xinput.c`. The
  Wine source is `dlls/xinput1_3/tests/xinput.c`. `dlls/xinputuap` has no `tests/` directory.
  Cited Wine tests: `test_set_state`, `test_get_state`, `test_get_keystroke`,
  `test_get_capabilities`, `test_get_batteryinformation`.
- `tests/hid_scaling.rs`: scaling and mapping cases, with a comment citing the LX check in
  `test_hid_reports`/`check_hid_caps` of `xinput.c`.
- `tests/controller_table.rs`: table behavior (slots, packets, output, read failures, keystroke
  edge persistence, guide masking, capabilities), derived from `main.c`.
- `src/checks.rs` (unit tests): keystroke edges, thresholds, all eight thumbstick directions
  (`js_vk_offs` in `main.c`), argument checks, export table.
- `test_get_dsoundaudiodevice` in `xinput.c` tests `XInputGetDSoundAudioDeviceGuids`, which
  `xinputuap.spec` does not export. It is not ported.

## Discrepancies with Wine

- (a) Trigger and thumbstick capability values use the 3 / 7 quirk of `controller_check_caps`
  (see `TRIGGER_CAP`, `THUMB_CAP`) and are not derived from the HID descriptor.
- (b) `xinput.c` (lines 73–75) says stored vibration replays on re-enable. The code does not
  replay it: `HID_set_state` runs while the device is still disabled. The port matches the code.
- (c) A degenerate axis range (`min == max`) gives `min - 1` through `MulDiv(-1)`.
- (d) Keystrokes use the raw cached values, so the guide bit is present in the state but not
  reported as a button edge.
- (e) Unread report fields keep their previous values.
- (f) `add_device` returns true for unsupported devices and false only when the table is full,
  even for unsupported paths.
- (g) Disabling an already-disabled device does not zero its stored vibration.
- (h) The battery test accepts `ERROR_SUCCESS`, but `main.c` returns `ERROR_NOT_SUPPORTED` for a
  connected pad. The port follows `main.c`.
- (i) With neither registry key present, Wine reads an uninitialized buffer. The port treats the
  device as not disabled.
- (j) The LY/RY/Z expectations in `xinput.c` depend on the test device descriptor and are not
  modeled.
- (k) `bit_size` outside 1..=32 and degenerate ranges are C undefined behavior in Wine. The port
  defines them.
- (l) Wrapping arithmetic in `scale_value` and `mul_div` where C is undefined behavior.
- (m) Trigger and thumbstick `as u8` / `as i16` casts wrap degenerate-range results.

## Not ported

- `SetupDi` device enumeration and the devnotify window; the update thread and `start_update_thread`.
- Registry I/O: `get_registry_keys`, `HidD_GetProductString`, deviceinterface key monitoring.
- `HidD` / `HidP` open and failure paths, including `HidD_GetAttributes`.
- `ReadFile`, `CancelIoEx`, overlapped I/O; enable I/O failure and re-arm failure (modeled as
  `io_failed` / `read_failed` only).
- `check_waveform_caps` HID descriptor parsing: rumble and buzz capability are inputs to the model.
- HID output report byte layout; `HidD_SetOutputReport` failure (logged as a warning only in Wine).
- `DllMain`, critical sections, `SRWLOCK` state locks, `INIT_ONCE`.
- NULL-pointer checks on output arguments (the Rust signatures take values).
- `XInputGetDSoundAudioDeviceGuids`, `XInputGetStateEx`, `XInputGetCapabilitiesEx`: not exported
  by `xinputuap.spec`.
- `XINPUT_CAPABILITIES_EX` id fields.
- Allocation failures (`malloc` returning NULL).
- `MAX_PATH` truncation of device paths.
- `wcsicmp` locale semantics (the path comparison is an ASCII approximation).
- `XINPUT_BATTERY_INFORMATION.BatteryLevel` values.
- The `reserved` parameter errors of `XInputGetKeystroke`.
- `XInputGetAudioDeviceIds` real behavior (it is a stub in Wine too).
