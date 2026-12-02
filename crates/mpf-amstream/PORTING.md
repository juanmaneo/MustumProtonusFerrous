# Wine amstream port status

Reference: Wine 11.22, `dlls/amstream`. This directory is substantial implementation code,
not an empty or stub-only DLL. This Rust crate remains a **partial, headless model**, not a
COM DLL replacement.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage after this change |
| --- | --- | --- |
| `main.c` | Five-class factory table, factory QI, construction followed by object QI | Table selection, factory IID checks (before CLSID lookup), aggregation rejection; no object activation/refcounts/object QI |
| `audiodata.c` | Buffer ownership/replacement, actual byte count, PCM format | Existing `audio_data` model; borrowed slices enforce Rust bounds |
| `audiostream.c` | Format negotiation, pin identity, fixed media-type enumerator | Format checks, connection/disconnection, direction check ordering, purpose/type, fixed type and independent enumerator cursor/clone/skip/reset |
| `audiostream.c` | Receive/update FIFO queues, copy across sample boundaries, timestamps, EOS, flushing, state changes | Added deterministic single-threaded model; pending/busy/completion status, actual byte count, partial/empty EOS, empty input and segment timestamps |
| `audiostream.c` | Sample Update argument validation and wait/event behavior | Flags and event/APC-presence validation; no blocking wait or event signaling |
| `audiostream.c` | COM interfaces, allocator negotiation, filter joins and clock/EOS/flush notifications | Not implemented |
| `ddrawstream.c` | DirectDraw formats, surfaces/palettes, pin connections, sample updates and state | Only existing pixel-format/subtype, format compatibility and QueryAccept helpers; most behavior remains unported |
| `multimedia.c` | Multimedia-stream initialization, graph management, stream collection, opening/rendering sources, seek/state/time coordination | Not implemented (only factory constructor selection) |
| `filter.c` | Stream/pin management, filter state, clock/time handling, waiting, EOS coordination and graph notifications | Not implemented (only factory constructor selection) |

Wine also has explicit stubs (for example several stream allocation/sharing methods and
unsupported input-pin methods). They have not been replaced with invented functionality.
No behavior is inferred from the DLL export names.

## Portable-model boundaries

- Existing HRESULT-returning APIs retain their convention. New fallible handle/creation APIs
  use `SampleError` / `ComError`, each with its HRESULT mapping.
- `AudioMediaStream` now has a buffer lifetime parameter. Inferred/default construction still
  works; explicitly named stream types in structs/signatures may need a lifetime argument.
- A stream owns its samples until dropped. `SampleId` values are scoped to their originating
  stream, not globally unique COM identities. Out-of-range IDs are rejected.
- `receive` copies the input bytes. Wine instead retains an aliased `IMediaSample` buffer.
  Rust mutable access to a pending output buffer returns `SampleError::Busy`; Wine does not
  impose that restriction. COM-shared `IAudioData` objects and release/refcount behavior are
  not modeled.
- Pending synchronous `update_sample(..., 0)` returns `MS_S_PENDING` rather than blocking.
  Callers poll completion after supplying input/EOS. The event/APC boolean arguments model
  pointer presence only: Wine rejects either mechanism rather than invoking it.
- `begin_flush` returns the cancelled-EOS flag Wine passes to the filter. No filter callback
  is issued. `new_segment` takes only the start because Wine ignores stop/rate here.
- Timestamp arithmetic preserves Wine's unsigned 32-bit multiplication/addition wrap. The
  segment/timestamp addition uses defined wrapping arithmetic rather than C signed overflow.
- Connection format validation allows a zero average byte rate, as Wine does. Queue copying
  is deferred if the connected rate is zero or the connection was removed, rather than
  dividing by zero or dereferencing absent format storage. EOS can still finish updates.
  These invalid-use paths are safety adaptations, not claims about Wine crash outcomes.
- `receive_connection` takes the media-type header and wave format separately: their format
  tags must agree. Oversized input slices and inconsistent buffer descriptions are rejected
  instead of permitting C pointer/length misuse. A format is compared field-by-field rather
  than using a Rust struct's padding bytes.
- Enumeration returns `(HRESULT, Option<EnumeratedMediaType>)`: Wine produces at most one
  entry regardless of requested count. This avoids allocation and output-pointer semantics;
  COM `E_POINTER` and allocator failures are not modeled by this value-returning API.
- `ClassFactory::creation_target` selects a constructor and checks aggregation; it does not
  create a COM object or guarantee that a requested object interface exists.

## Tests and sources

New public-API tests are separate integration tests:
`tests/audio_stream_pipeline.rs`, `tests/audio_stream_update_options.rs`, and
`tests/class_factory.rs`. They were added and run before their missing APIs were implemented
(the initial runs failed to compile), then run successfully after implementation.
Expectations were derived from `audiostream.c` and `main.c`, with checks against
`tests/amstream.c` (receive, update, completion, flush, state, format and enumeration tests).
The five constructors' aggregation checks also come from `audiodata.c`, `ddrawstream.c`,
`multimedia.c`, and `filter.c`. GUIDs/constants come from Wine's `amstream.idl`,
`mmstream.idl`, `unknwn.idl`, `axcore.idl`, `vfwmsgs.h`, and `winerror.h`.
The new tests do not execute Wine or claim a new differential C oracle run.

Baseline limitation: the pre-existing `tests/audio_data.rs` has two tests that expect
`set_buffer(u32::MAX, None)` to fail allocation. That allocation succeeds on this host,
so those tests failed before and after this change. They are left unchanged; an arbitrary
4-GiB allocation cap would invent behavior not present in Wine.
