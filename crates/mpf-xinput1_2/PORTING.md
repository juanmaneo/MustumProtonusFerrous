# Wine xinput1_2 port status

Reference: Wine 11.22, `dlls/xinput1_2`. That directory contains only `Makefile.in` and
`xinput1_2.spec`; it has no `tests/` directory. `Makefile.in` sets `PARENTSRC = ../xinput1_3`,
so the implementation is `dlls/xinput1_3/main.c`, built as `xinput1_2.dll` with the five exports
in `xinput1_2.spec`. This Rust crate is a **partial, headless model**: it has no HID device,
threads, registry access, or DLL entry points. Its status is `partial`.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage after this change |
| --- | --- | --- |
| `xinput1_2.spec` | Five `@ stdcall` exports: `XInputEnable`, `XInputGetCapabilities`, `XInputGetDSoundAudioDeviceGuids`, `XInputSetState`, `XInputGetState` | `EXPORTS`, `MODULE_NAME`, `is_export` (names only; no export table is generated) |
| `Makefile.in` | `MODULE`, `IMPORTS = hid setupapi advapi32 user32`, `PARENTSRC` | Module name only; import libraries are not modeled |
| `main.c` `xinput_get_state` / `XInputGetState` | Null/index checks, cache hit, one `update_controller_list()` refresh for an empty slot, guide masking on the returned copy | `validate_state_call`, `get_state`, `StateCache`, `mask_guide_button` |
| `main.c` `read_controller_state` | Button usages (first 11), guide bit from the vendor page, hat switch, axes; buttons are rebuilt each report and absent axes keep the cached value; the cache is updated only while enabled | `read_gamepad`, `AxisValue`, `hat_switch_buttons`, `scale_hid_value`, `publish_report` |
| `main.c` `sign_extend` / `scale_value`, `MulDiv` (`dlls/kernelbase/main.c`) | HID value scaling into XInput ranges | `scale_hid_value`, private `mul_div` |
| `main.c` `controller_check_caps`, `controller_init` | Axis presence, sizeof-based maxima, force-feedback detection | `gamepad_capabilities`, `Capabilities`, `axis_for_usage`, `classify_haptic` |
| `main.c` `XInputGetCapabilities` / `XInputGetCapabilitiesEx` | Index and flag checks, subtype check, refresh of an empty slot, then copy of the capabilities | `check_capabilities_args`, `get_capabilities` (the exported `XInputGetCapabilities` calls the Ex path with `unk = 1`) |
| `main.c` `XInputSetState` / `HID_set_state` | Index check, refresh of an empty slot, motor values stored, report only when enabled and changed | `validate_set_state_index`, `set_state`, `Controller::set_vibration` |
| `main.c` `XInputEnable` / `controller_enable` / `controller_disable` | Enable/disable of every opened controller; zero-motor report on disable | `enable_controllers`, `Controller::enable`, `Controller::disable` |
| `main.c` `XInputGetDSoundAudioDeviceGuids` | Wine marks this a stub (`FIXME ... stub!`): it validates arguments and returns `ERROR_NOT_SUPPORTED` when a device is open, `ERROR_DEVICE_NOT_CONNECTED` otherwise | `get_dsound_audio_device_guids`, matching the stub's results; no GUIDs are produced |
| `main.c` `device_is_overridden` | Registry override (`override` or `disabled`) takes precedence over the default key | `is_overridden(app_value, default_value)`; the caller performs the product-string lookup and registry reads |
| `main.c` `find_opened_device` | Reuses the first free slot or the slot whose path matches (`wcsicmp`) | `find_device_slot` and `is_supported_device` (path comparison is ASCII-only) |
| `main.c` `hid_update_thread_proc`, `start_update_thread`, `xinput_cs`, `update_event` | Background HID reads, critical sections, wakeups | Not implemented (the headless model has no threads or locks) |
| `main.c` `update_controller_list`, `try_add_device`, `try_remove_device`, `open_device_at_index` | HID enumeration, `CreateFileW`, `HidD_GetPreparsedData`, `HidP_GetCaps` usage checks, `ReadFile` I/O | Not implemented; the caller supplies the parsed axis/button/haptic values |
| `main.c` `HidD_GetAttributes` in `XInputGetCapabilitiesEx` | Vendor, product and version IDs copied into the Ex structure; failure reports `ERROR_DEVICE_NOT_CONNECTED` | Not implemented; `XInputGetCapabilities` (the 1.2 export) returns no vendor fields anyway |
| `main.c` `HID_set_state` output path (`HidP_InitializeReportForID`, `HidP_SetUsageValue`, `HidD_SetOutputReport`) | Output report encoding and write | Not implemented; `Controller::set_vibration` returns the motor pair instead of writing a report |
| `main.c` `get_registry_keys`, `device_is_overridden` registry reads, `xinput_devnotify_wndproc`, `controller_destroy` | Registry lookups, device-interface notifications, device teardown | Not implemented |
| `main.c` `XInputGetStateEx`, `XInputGetBatteryInformation`, `XInputGetKeystroke` | Present in `xinput1_3`, not exported by `xinput1_2.spec` | Not ported; not part of this DLL |

No behavior is inferred from export names. Each Rust function above exists only where Wine's
source implements the corresponding behavior.

## Portable-model boundaries

- Functions that refresh an empty slot take `refresh: &mut dyn FnMut(...)`, a non-generic
  parameter that replaces Wine's `update_controller_list()` call. The caller supplies the refresh
  step, which is not modeled here. Callers pass `&mut |...| ...`. An earlier `impl FnOnce`
  parameter produced generic instantiation records in the library build that no test could
  cover, so the non-generic form was used to reach 100% coverage.
- `Controller` holds no HID handle. `set_vibration` and `disable` return the report the caller
  must write, and `enable_controllers` returns `(index, report)` pairs, instead of calling
  `HidD_SetOutputReport`.
- `Controller::new` starts enabled with zeroed motors. In Wine, `controller_init` sets
  `enabled = FALSE`, then calls `controller_enable`, which starts an overlapped `ReadFile` and sets
  `enabled = TRUE`. The zeroed motors send no report. Only the enabled state is modeled.
- `StateCache::set` ignores out-of-range indices. Wine indexes a fixed array and relies on its
  callers to validate indices first.
- `scale_hid_value` maps bit widths outside `1..=32` and inverted logical ranges to 0. Wine does
  not check these cases. This is a safety adaptation, not a claim about Wine behavior.
- `scale_hid_value` uses `i64` span arithmetic. Wine uses 32-bit `LONG` values, so the two differ
  only when the target span does not fit in `i32`. The final addition wraps like Wine.
- `mul_div` returns -1 for a zero divisor, as Wine's `MulDiv` does. A zero logical span therefore
  yields `target_min - 1`, which is reproduced rather than corrected.
- `read_gamepad` reads at most 11 button usages (`USAGE buttons[11]` in Wine).
- Path matching uses ASCII `eq_ignore_ascii_case`, an approximation of Wine's `wcsicmp`.
  Non-ASCII device paths are not case-folded.
- `get_state` clears the guide bit only on the returned copy, as in Wine. The cached value keeps
  the bit.

## Deviations and source discrepancies

- **Trigger and thumb maxima.** `controller_check_caps` computes
  `(1 << (sizeof(field) + 1)) - 1` (`main.c` lines 243-253). The sizeof is that of the field's type,
  so the advertised maxima are 3 for triggers and 7 for thumbs, not 255 and 32767. This port keeps
  that arithmetic (`TRIGGER_CAPS`, `THUMB_CAPS` in `src/capabilities.rs`).
- **Force-feedback motor maxima.** `controller_init` advertises FFB motors at 255/255
  (`main.c` lines 280-281), not `u16::MAX`.
- **`XInputEnable` comment versus code.** The comment at `main.c` lines 849-852 says enabling
  resends the last vibration value. `controller_enable` calls `HID_set_state` before setting
  `enabled = TRUE`, and `HID_set_state` returns early while disabled, so no report is sent.
  This port follows the code: `Controller::enable` sends nothing. The test
  `enable_never_resends_stored_vibration` in `tests/rumble.rs` records this.
- **Disable.** `controller_disable` sends a zero report only when the controller was enabled and
  supports FFB. A disabled controller is left unchanged.
- **Stored motors while disabled.** `HID_set_state` stores motor values even while disabled and
  reports only changed values once enabled. The stored value is not resent on enable.

## Status

`partial`, because these Wine behaviors are not ported:

- HID enumeration, device open and removal, `ReadFile` reporting, and read failure paths
  (`controller_destroy` on access-denied, invalid-handle, or disconnected read errors).
- The update thread, critical sections, and the update event.
- Registry override reads and device-interface change notifications.
- `HidD_GetAttributes` vendor/product/version fields and the failure-to-not-connected mapping.
- Output-report encoding and the `HidD_SetOutputReport` write.
- The `XInputEnable` enable-failure path (`controller_destroy` when `controller_enable` fails).

Conformance seeds: none. Wine's `dlls/xinput1_2` has no `tests/` directory, and the
`dlls/xinput1_3/tests` directory covers a different DLL, so it is not used.

## Tests

Public-API integration tests are in `tests/hid.rs`, `tests/state.rs`, `tests/rumble.rs`, and
`tests/capabilities.rs`. Unit tests are in `src/checks.rs`. Expectations come from `main.c`,
`dlls/kernelbase/main.c`, and `xinput1_2.spec`. No Wine test is cited because none exists for
this DLL. The coverage gate is 100% regions, lines and functions for every file in this crate.
