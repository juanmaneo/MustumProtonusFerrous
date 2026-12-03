# Wine `avifile.dll16` port status

Reference: Wine 11.22, `dlls/avifile.dll16`. The crate is a headless Rust model of selected wrapper behavior, not a Win16 DLL replacement.

## Inventory and coverage

| Wine source | Implemented behavior | Rust coverage |
| --- | --- | --- |
| `main.c`: `alloc_segptr_frame` / `free_segptr_frame` | Selector-array cache keyed by buffer pointer and size; selector release order; segmented pointer; per-selector base and inclusive limit calculations | `FrameWrapper`, `FrameSegment`, `SegmentedPointer` |
| `main.c`: `AVIStreamGetFrameOpen16`, `AVIStreamGetFrame16`, `AVIStreamGetFrameClose16` | Backend-open failure, wrapper-allocation failure and backend close, frame-position forwarding, `biSize + biSizeImage` DWORD wrap, NULL paths, and selector cleanup | `FrameHandle`, `get_frame_16`, `close_frame_16` |
| `main.c`: `AVIFileCreateStream16` | NULL passthrough, field-by-field `AVISTREAMINFO16` conversion to ANSI form, signed RECT widening, and backend result forwarding | `file_create_stream_16`, `stream_info_16_to_a` |
| `main.c`: `AVIStreamInfo16` | NULL passthrough, size guard, ANSI backend call, success-only output conversion, RECT narrowing, and HRESULT forwarding | `stream_info_16`, `stream_info_size_is_valid`, `stream_info_a_to_16` |
| `main.c`: local `AVISTREAMINFO16` and Win32 `AVISTREAMINFOA` layouts | C-layout structure models (132 and 140 bytes, respectively) | `AviStreamInfo16`, `AviStreamInfoA` |
| `avifile.dll16.spec`: `variable` entries | Five GUID word arrays: `IID_IAVISTREAM`, `IID_IAVIFILE`, `IID_IAVIEDITSTREAM`, `IID_IGETFRAME`, and `CLSID_AVISIMPLEUNMARSHAL` | `exports.rs` |
| `avifile.dll16.spec`: thunked functions and stubs | Not ported | See boundary below |

## Portable-model boundaries

- AVI/COM calls are injected as callbacks; the crate does not perform Win16 or Win32 ABI calls. `HeapAlloc` is represented by a supplied allocation result. `HeapFree` is implicit in consuming the handle; backend close is injected.
- Selector allocation and operations (`AllocSelectorArray16`, `FreeSelector16`, `SetSelectorBase`, and `SetSelectorLimit16`) are modeled as selector values, callbacks, and queryable segment data; no host selector state is changed.
- `FrameWrapper::map` takes `&mut dyn FnMut` callbacks and delegates release logic to one non-generic helper. This keeps coverage on the shared implementation instead of producing per-closure generic instantiations.
- The C size addition and selector arithmetic use explicit wrapping operations. Negative `LONG` size passes the same unsigned comparison against `sizeof` as Wine's C expression.
- Wine uses `strcpy` for the 64-byte names. For a NUL-terminated source the conversion copies through its terminator. The Rust helper bounds unterminated input to 63 bytes and terminates the result; this is a memory-safety adaptation, not a claim that Wine bounds its C copy.
- `Option` represents NULL wrapper/backend results. Pointer validity, heap exhaustion details, COM reference counts, and ABI-level faults are not modeled.

## Not ported

The spec's stub exports remain unimplemented: `WEP`, `DLLGETCLASSOBJECT`, `DLLCANUNLOADNOW`, `___EXPORTEDSTUB`, `AVIMAKECOMPRESSEDSTREAM`, `AVIMAKEFILEFROMSTREAMS`, `AVIMAKESTREAMFROMCLIPBOARD`, `AVISAVE`, `AVISAVEV`, `AVISAVEOPTIONS`, editable-stream operations, and clipboard operations, plus `AVISTREAMBEGINSTREAMING` / `AVISTREAMENDSTREAMING`. The spec's thunked exports such as `AVIFileInit`, `AVIFileOpen`, `AVIStreamRead`, and `AVIStreamWrite` are implemented by Wine's `dlls/avifil32`, not by `avifile.dll16/main.c`, and are not modeled here. No behavior is inferred from export names.

## Tests and sources

`dlls/avifile.dll16` has no `tests/` directory, so no Wine conformance tests were available to seed. The local public-API integration tests cover the implemented paths against `main.c`; the `dlls/avifil32/tests/api.c` tests exercise the 32-bit backend rather than this 16-bit wrapper and were not treated as wrapper conformance tests. The crate's `tests/exports.rs` checks the spec GUID words and their in-memory byte order.
