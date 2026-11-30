//! Portable behavior from Wine 11.22 `dlls/avifile.dll16/main.c`.
//!
//! Ported from the wrapper's deterministic logic:
//! - `AVIFileCreateStream16` (`AVISTREAMINFO16` to `AVISTREAMINFOA` field conversion):
//!   [`stream_info_16_to_a`].
//! - `AVIStreamInfo16`'s size guard, null passthrough, backend call and successful field
//!   conversion: [`stream_info_16`].
//! - `alloc_segptr_frame` / `free_segptr_frame` selector cache, segmented pointer and per-selector
//!   layout: [`FrameWrapper`].
//!
//! The actual ABI calls are not reproduced: AVI/COM operations, heap allocation, selector
//! allocation and selector mutation are supplied by Wine/Windows in the original. This crate
//! models the portable values and state transitions without invoking Win16 or Win32 APIs.
//! `AVIStreamGetFrameOpen16`'s heap wrapper and the export stubs therefore remain outside the port.

mod frame;
mod stream_info;

#[cfg(test)]
mod checks;

pub use frame::{FrameSegment, FrameWrapper, SegmentedPointer, SELECTOR_SHIFT, SELECTOR_SIZE};
pub use stream_info::{
    stream_info_16, stream_info_16_to_a, stream_info_a_to_16, stream_info_size_is_valid,
    AviStreamInfo16, AviStreamInfoA, Rect16, Rect32, AVIERR_BADSIZE, S_OK,
};
