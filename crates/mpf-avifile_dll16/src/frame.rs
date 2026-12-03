//! Portable model of the selector bookkeeping in `alloc_segptr_frame` and `free_segptr_frame`.

use crate::S_OK;

/// Wine's selector-array entries advance by `1 << __AHSHIFT` selector units.
pub const SELECTOR_SHIFT: u32 = 3;
pub const SELECTOR_SIZE: u32 = 0x1_0000;

/// A Win16 far pointer expressed as its selector and offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentedPointer {
    pub selector: u16,
    pub offset: u16,
}

impl SegmentedPointer {
    /// Equivalent to `MAKESEGPTR(selector, offset)` as a 32-bit value.
    pub const fn raw(self) -> u32 {
        ((self.selector as u32) << 16) | self.offset as u32
    }
}

/// The base and inclusive limit configured for one selector by `alloc_segptr_frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSegment {
    pub selector: u16,
    pub linear_base: u32,
    pub limit: u32,
}

/// The pointer and size fields read from a successful `AVIStreamGetFrame` result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitmapFrame {
    pub ptr: u32,
    pub bi_size: u32,
    pub bi_size_image: u32,
}

/// State Wine allocates around the backend `PGETFRAME` returned by `AVIStreamGetFrameOpen`.
#[derive(Debug)]
pub struct FrameHandle<T> {
    backend: T,
    mapping: FrameWrapper,
}

/// Cached state held in Wine's `frame_wrapper16` (excluding the underlying `PGETFRAME`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameWrapper {
    ptr: u32,
    size: u32,
    selector: u16,
    count: u16,
}

impl FrameWrapper {
    /// Maps a frame buffer, reusing selectors only when both pointer and size are unchanged.
    ///
    /// `allocate` models `AllocSelectorArray16(count)` and returns zero on allocation failure.
    /// Existing selectors are released first on a cache miss, in the same selector order used by
    /// `free_segptr_frame`. Segment bases and limits are available through [`Self::segment`].
    ///
    /// The callbacks are taken as trait objects so that every caller shares one compiled body.
    pub fn map(
        &mut self,
        ptr: u32,
        size: u32,
        free_selector: &mut dyn FnMut(u16),
        allocate: &mut dyn FnMut(u16) -> u16,
    ) -> Option<SegmentedPointer> {
        if self.selector != 0 {
            if self.ptr == ptr && self.size == size {
                return Some(SegmentedPointer {
                    selector: self.selector,
                    offset: 0,
                });
            }
            self.release(free_selector);
        }

        self.ptr = ptr;
        self.size = size;
        self.count = size.wrapping_add(0xffff).wrapping_div(SELECTOR_SIZE) as u16;
        self.selector = allocate(self.count);
        if self.selector == 0 {
            return None;
        }
        Some(SegmentedPointer {
            selector: self.selector,
            offset: 0,
        })
    }

    /// Releases the cached selector array. Matches Wine's no-op when no selector was allocated.
    pub fn free(&mut self, mut free_selector: impl FnMut(u16)) {
        self.release(&mut free_selector);
    }

    fn release(&mut self, free_selector: &mut dyn FnMut(u16)) {
        if self.selector == 0 {
            return;
        }
        for index in 0..self.count {
            free_selector(
                self.selector
                    .wrapping_add(index.wrapping_shl(SELECTOR_SHIFT)),
            );
        }
        self.selector = 0;
    }

    /// Computes the segment fields set by Wine's loop, if `index` names an allocated selector.
    pub fn segment(&self, index: u16) -> Option<FrameSegment> {
        if self.selector == 0 || index >= self.count {
            return None;
        }
        let offset = u32::from(index).wrapping_mul(SELECTOR_SIZE);
        let remaining = self.size.wrapping_sub(offset);
        Some(FrameSegment {
            selector: self
                .selector
                .wrapping_add(index.wrapping_shl(SELECTOR_SHIFT)),
            linear_base: self.ptr.wrapping_add(offset),
            limit: remaining.wrapping_sub(1),
        })
    }

    pub const fn selector_count(&self) -> u16 {
        self.count
    }

    pub const fn selector(&self) -> u16 {
        self.selector
    }

    pub const fn buffer(&self) -> (u32, u32) {
        (self.ptr, self.size)
    }
}

impl<T> FrameHandle<T> {
    /// Models `AVIStreamGetFrameOpen16`: a failed backend open creates no wrapper. When the
    /// wrapper allocation fails (`HeapAlloc` in Wine), the new backend is closed and no handle is
    /// returned.
    pub fn open(
        backend: Option<T>,
        allocate_wrapper: impl FnOnce() -> bool,
        close_backend: impl FnOnce(T),
    ) -> Option<Self> {
        let backend = backend?;
        if !allocate_wrapper() {
            close_backend(backend);
            return None;
        }
        Some(Self {
            backend,
            mapping: FrameWrapper::default(),
        })
    }

    /// Models `AVIStreamGetFrame16` for a non-null wrapper.
    ///
    /// The mapped size is `biSize + biSizeImage` in 32-bit `DWORD` arithmetic, as in Wine.
    /// `None` means the backend returned no frame; cached selectors remain unchanged.
    pub fn get_frame(
        &mut self,
        pos: i32,
        get_frame: impl FnOnce(&mut T, i32) -> Option<BitmapFrame>,
        mut free_selector: impl FnMut(u16),
        mut allocate: impl FnMut(u16) -> u16,
    ) -> Option<SegmentedPointer> {
        let frame = get_frame(&mut self.backend, pos)?;
        let size = frame.bi_size.wrapping_add(frame.bi_size_image);
        self.mapping
            .map(frame.ptr, size, &mut free_selector, &mut allocate)
    }

    /// Models `AVIStreamGetFrameClose16`: returns the backend result and then frees selectors.
    pub fn close(self, close: impl FnOnce(T) -> u32, free_selector: impl FnMut(u16)) -> u32 {
        let hr = close(self.backend);
        let mut mapping = self.mapping;
        mapping.free(free_selector);
        hr
    }
}

/// Models `AVIStreamGetFrame16`: a NULL `PGETFRAME` returns no pointer without touching the
/// backend or the selector cache.
pub fn get_frame_16<T>(
    handle: Option<&mut FrameHandle<T>>,
    pos: i32,
    get_frame: impl FnOnce(&mut T, i32) -> Option<BitmapFrame>,
    free_selector: impl FnMut(u16),
    allocate: impl FnMut(u16) -> u16,
) -> Option<SegmentedPointer> {
    handle?.get_frame(pos, get_frame, free_selector, allocate)
}

/// Models `AVIStreamGetFrameClose16`: a NULL `PGETFRAME` returns `S_OK` and closes nothing.
pub fn close_frame_16<T>(
    handle: Option<FrameHandle<T>>,
    close: impl FnOnce(T) -> u32,
    free_selector: impl FnMut(u16),
) -> u32 {
    handle.map_or(S_OK, |handle| handle.close(close, free_selector))
}
