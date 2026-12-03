//! Portable behavior from Wine 11.22 `dlls/avifile.dll16/main.c` and `avifile.dll16.spec`.
//!
//! Ported from the wrapper's deterministic logic:
//! - `AVIFileCreateStream16` (`AVISTREAMINFO16` to `AVISTREAMINFOA` field conversion and the
//!   backend call): [`file_create_stream_16`], built on [`stream_info_16_to_a`].
//! - `AVIStreamInfo16`'s size guard, null passthrough, backend call and successful field
//!   conversion: [`stream_info_16`].
//! - `alloc_segptr_frame` / `free_segptr_frame` selector cache, segmented pointer and per-selector
//!   layout: [`FrameWrapper`].
//! - `AVIStreamGetFrameOpen16` / `AVIStreamGetFrame16` / `AVIStreamGetFrameClose16` control flow
//!   around the backend `PGETFRAME`: [`FrameHandle`], [`get_frame_16`] and [`close_frame_16`].
//! - The `variable` data exports in the spec (`IID_IAVISTREAM`, `IID_IAVIFILE`,
//!   `IID_IAVIEDITSTREAM`, `IID_IGETFRAME`, `CLSID_AVISIMPLEUNMARSHAL`).
//!
//! The actual ABI calls are not reproduced: AVI/COM operations, heap allocation, selector
//! allocation and selector mutation are supplied by Wine/Windows in the original. This crate
//! models the portable values and state transitions without invoking Win16 or Win32 APIs.
//! `HeapAlloc`/`HeapFree` are represented by the injected wrapper-allocation result, and the
//! spec's thunked and stub exports are outside this model (see `PORTING.md`).

mod exports;
mod frame;
mod stream_info;

pub use exports::{
    CLSID_AVISIMPLEUNMARSHAL, IID_IAVIEDITSTREAM, IID_IAVIFILE, IID_IAVISTREAM, IID_IGETFRAME,
};
pub use frame::{
    close_frame_16, get_frame_16, BitmapFrame, FrameHandle, FrameSegment, FrameWrapper,
    SegmentedPointer, SELECTOR_SHIFT, SELECTOR_SIZE,
};
pub use stream_info::{
    file_create_stream_16, stream_info_16, stream_info_16_to_a, stream_info_a_to_16,
    stream_info_size_is_valid, AviStreamInfo16, AviStreamInfoA, Rect16, Rect32, AVIERR_BADSIZE,
    S_OK,
};
