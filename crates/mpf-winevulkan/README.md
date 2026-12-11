# mpf-winevulkan

Portable, safe Wine Vulkan loader policy, not a Vulkan driver or renderer.
Global procedure lookup still returns identifiers rather than callable function
pointers. No instance/device creation, host driver loading, or dispatch is added.

## Instance extension enumeration

`enumerate_instance_extension_properties` implements the filtering and bounded
copy stage after a **successful** host instance-extension enumeration. Its inputs
are the host properties and the Wine graphics driver's advertised client
capabilities (`vulkan_funcs.client_extensions`), not instance-enabled extensions.
These are explicit production data inputs; there is no default driver or
alternate test-only entry point.

- Intersect the host list with Wine's 17-name client allowlist and the driver's
  client capabilities. Preserve host order, duplicates, and specification versions.
- Append `VK_KHR_win32_surface`, specification version 6, when the driver
  advertises it. Append even if the host already contains a Win32 surface property;
  duplicate driver capabilities do not cause additional appends.
- A count-only query ignores its input count. A data query writes at most the
  input capacity, reports the number written, and returns `VK_INCOMPLETE` only
  when visible entries were omitted. Unwritten output entries are unchanged.
- Any supplied layer name, including the empty C string, returns
  `VK_ERROR_LAYER_NOT_PRESENT` (-6) without changing either output.

`ExtensionProperties` borrows `CStr` names and is not an ABI-layout structure.
Counts are `usize`; data-query capacity is the smaller of the caller's count and
the output slice length. This safely defines oversized-count behavior where a C
caller with insufficient storage would have invalid memory access. No numeric
casts, allocation, FFI, or unsafe code are needed for this algorithm.

Initialization failure, host errors, allocation, and the host-enumeration retry
loop are deliberately outside this operation: callers provide completed host
data, not a simulated host result. Existing public APIs are unchanged. The crate
uses Rust edition 2024 and forbids unsafe code.

## Instance request validation

`validate_instance_create_request` checks requested extensions against the Wine
client allowlist and initialized driver capabilities, then rejects explicit
layers. Unsupported extensions take precedence over layer errors. The returned
owned flags contain only requested names, deduplicated in Wine declaration order;
Win32 surface remains a client flag, not a host-ready extension list. This
bounded check does not create an instance or model initialization, allocation,
host errors, or instance output side effects.

## Device request validation

`validate_device_create_request` implements the bounded extension check performed
by Wine's `vkCreateDevice`. `physical_device_extensions` is the set of extension
capabilities for the already-selected physical device as exposed to Wine; it is
not an arbitrary host extension list or capabilities from another device. Every
requested name must match both Wine's 393-name `ALL_VK_CLIENT_DEVICE_EXTS`
allowlist and that selected device's capabilities. A host-supported extension
outside the client allowlist is still rejected with
`VK_ERROR_EXTENSION_NOT_PRESENT` (-7).

The returned `ValidatedDeviceRequest` contains only requested extensions, unique
and ordered as in Wine's declaration. An empty request succeeds, and one
unsupported name rejects the whole request. This operation does not create a
device or model queue/feature validation, allocation, host calls, dispatch, or
output-handle side effects. Device layer semantics and other `vkCreateDevice`
behavior are intentionally not inferred from this extension-only path.

## Wine 11.22 oracle

Inspected individual files from tag `wine-11.22`; no reference checkout is needed:

- [`dlls/winevulkan/loader.c:353-359`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/loader.c#L353-L359):
  `is_instance_extension_supported` accepts only known client names with the
  corresponding advertised driver capability.
- [`dlls/winevulkan/loader.c:362-369`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/loader.c#L362-L369):
  `is_device_extension_supported` expands `ALL_VK_CLIENT_DEVICE_EXTS` and returns
  the selected physical device's capability bit for a matching name.
- [`dlls/winevulkan/loader.c:617-632`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/loader.c#L617-L632):
  `vkCreateDevice` checks each requested extension and returns
  `VK_ERROR_EXTENSION_NOT_PRESENT` on the first unsupported name, before its
  client device allocation.
- [`include/wine/vulkan.h:23498-23892`](https://github.com/wine-mirror/wine/blob/wine-11.22/include/wine/vulkan.h#L23498-L23892):
  the complete Wine 11.22 `ALL_VK_CLIENT_DEVICE_EXTS` list mirrored by
  `src/device_extensions.rs`; it is intentionally not `ALL_VK_DEVICE_EXTS`,
  which also includes host-only names.
- [`dlls/winevulkan/loader.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/loader.c):
  `vkCreateInstance` validates extensions before publishing the instance handle,
  and clears the output on any later failure. Line numbers were not verified.
- [`dlls/win32u/vulkan.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/win32u/vulkan.c):
  `convert_instance_create_info` rejects explicit layers before mapping extensions.
- [`loader.c:468-508`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/loader.c#L468-L508):
  layer rejection precedes output mutation; lines 493-508 filter/copy host
  properties, append the Win32 property, and compute status/count. The unavailable
  driver branch at 484-488 and host call at 490-491 are outside the implemented
  successful-host stage.
- [`dlls/winevulkan/vulkan.c:250-268`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/winevulkan/vulkan.c#L250-L268):
  initialization obtains `instance_extensions` from the graphics driver's
  `client_extensions`, independently of host property names.
- [`include/wine/vulkan.h:23988-24005`](https://github.com/wine-mirror/wine/blob/wine-11.22/include/wine/vulkan.h#L23988-L24005):
  all 17 `ALL_VK_CLIENT_INSTANCE_EXTS` names.
- [`include/wine/vulkan.h:916-917`](https://github.com/wine-mirror/wine/blob/wine-11.22/include/wine/vulkan.h#L916-L917):
  Win32 surface name and specification version 6.
- [`dlls/vulkan-1/tests/vulkan.c:391-408`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/vulkan-1/tests/vulkan.c#L391-L408):
  public Wine tests reject xcb/xlib instance extensions. This is the public Vulkan
  test location; `dlls/winevulkan` has no test directory at this tag. The new Rust
  integration suite additionally exercises the filtering/copy algorithm's output
  semantics directly through its public API.

## Focused validation

Run from the workspace root:

```sh
cargo test -p mpf-winevulkan --all-targets
cargo clippy -p mpf-winevulkan --all-targets -- -D warnings
```
