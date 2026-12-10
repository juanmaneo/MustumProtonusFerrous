//! Safe model of `dlls/ntdll/rtlbitmap.c`: the `RTL_BITMAP` operations.
//!
//! C-to-Rust mapping:
//! - `RTL_BITMAP` (a header with `SizeOfBitMap` and `Buffer`) becomes [`RtlBitMap`],
//!   which owns its storage. The `Buffer` pointer becomes a `Vec<u32>`. The bit layout
//!   is Wine's: bit `i` lives in word `i / 32` at position `i % 32`.
//! - `RtlInitializeBitMap` is [`RtlBitMap::initialize`]. It checks that the buffer holds
//!   `ceil(size / 32)` words, a requirement the C code leaves to the caller.
//! - NULL checks are not representable: a bitmap is always a valid value.
//! - Out-parameters (`PULONG lpPos`, `PULONG pulStart`) become return values. The C
//!   "length 0 means no run" convention becomes `None`.
//! - The `~0U` "not found" sentinel becomes `None`.
//! - `BOOLEAN` becomes `bool`, and `CCHAR` becomes `Option<u8>` (`-1` becomes `None`).
//! - `TRACE` and `FIXME` calls are omitted.
//!
//! Deviations from the C code:
//! - Bits past `SizeOfBitMap` in the last word are padding. Searches, counts and
//!   `test_bit` never report them. Wine's byte-wise run scanners can count set or clear
//!   padding bits, so a run may be reported longer than the bitmap. This port clips every
//!   run to the size.
//! - Wine's byte-wise run scanners (`NTDLL_FindSetRun` / `NTDLL_FindClearRun`) add the
//!   in-byte offset of the first matching bit to the search position. That is only
//!   correct when the search starts on a byte boundary, so a run found mid-byte is
//!   reported at the wrong index there. This port reports the true bit index.
//! - `RtlInitializeBitMap` with an undersized buffer is undefined behaviour in C. Here it
//!   is [`BitmapError::BufferTooSmall`]. `RtlCheckBit` past the size is likewise
//!   [`BitmapError::IndexOutOfRange`].
//! - `RtlSetAllBits` and `RtlClearAllBits` compute the word count without overflow.
//!   Wine's `(size + 31) & ~31` wraps for sizes above `0xFFFF_FFE0`, so C clears too
//!   little there.
//! - Among runs of equal length, the order chosen by Wine's `qsort` call is unspecified.
//!   This port keeps the earlier run.
//! - `RtlFindLastBackwardRunSet` and `RtlFindLastBackwardRunClear` are stubs in Wine
//!   that always report no run. The ports do the same.
//! - `RtlFindFirstRunClear`, `RtlNumberOfSetBitsInRange` and
//!   `RtlNumberOfClearBitsInRange` are not in `rtlbitmap.c` and are not modelled.
//!   `RtlCheckBit` is a `static inline` function in `winternl.h`, modelled as
//!   [`RtlBitMap::test_bit`].

use std::cmp::Reverse;
use std::fmt;

const WORD_BITS: u32 = 32;

// `usize` must hold every `u32`, so the word-index conversions below never truncate.
const _: () = assert!(usize::BITS >= u32::BITS);

/// Errors from building a bitmap or addressing one of its bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitmapError {
    /// The buffer holds fewer words than the bitmap size requires.
    BufferTooSmall {
        /// Words needed for the bitmap size, `ceil(size / 32)`.
        required_words: usize,
        /// Words in the buffer that was passed in.
        provided_words: usize,
    },
    /// The bit index is at or past the bitmap size.
    IndexOutOfRange {
        /// The index that was requested.
        index: u32,
        /// The bitmap size in bits.
        size: u32,
    },
}

impl fmt::Display for BitmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooSmall {
                required_words,
                provided_words,
            } => write!(
                f,
                "bitmap buffer holds {provided_words} words but {required_words} are required"
            ),
            Self::IndexOutOfRange { index, size } => {
                write!(f, "bit index {index} is outside a bitmap of {size} bits")
            }
        }
    }
}

impl std::error::Error for BitmapError {}

/// A run of consecutive bits that share one value (`RTL_BITMAP_RUN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtlBitmapRun {
    /// Index of the first bit of the run (`StartingIndex`).
    pub starting_index: u32,
    /// Number of bits in the run (`NumberOfBits`).
    pub number_of_bits: u32,
}

/// A bitmap of `size` bits stored in 32-bit words (`RTL_BITMAP`).
///
/// Invariant: the storage holds at least `ceil(size / 32)` words. Words past that are
/// kept but never read or written by the bitmap operations.
#[derive(Debug, Clone)]
pub struct RtlBitMap {
    size: u32,
    words: Vec<u32>,
}

impl RtlBitMap {
    /// Creates a bitmap of `size_in_bits` bits over `buffer` (`RtlInitializeBitMap`).
    ///
    /// The buffer contents are kept as they are. Call [`RtlBitMap::clear_all_bits`] to
    /// clear them.
    ///
    /// # Errors
    ///
    /// Returns [`BitmapError::BufferTooSmall`] if `buffer` holds fewer than
    /// `ceil(size_in_bits / 32)` words.
    pub fn initialize(buffer: Vec<u32>, size_in_bits: u32) -> Result<Self, BitmapError> {
        let required_words = word_count_for(size_in_bits);
        if buffer.len() < required_words {
            return Err(BitmapError::BufferTooSmall {
                required_words,
                provided_words: buffer.len(),
            });
        }
        Ok(Self {
            size: size_in_bits,
            words: buffer,
        })
    }

    /// Returns the bitmap size in bits (`SizeOfBitMap`).
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Returns the storage, one `u32` per 32 bits, including any words past the size.
    pub fn buffer(&self) -> &[u32] {
        &self.words
    }

    /// Sets every bit in the first `ceil(size / 32)` words (`RtlSetAllBits`).
    ///
    /// Bits in the last word past the size are set too, as in the C code.
    pub fn set_all_bits(&mut self) {
        self.fill_words(u32::MAX);
    }

    /// Clears every bit in the first `ceil(size / 32)` words (`RtlClearAllBits`).
    ///
    /// Bits in the last word past the size are cleared too, as in the C code.
    pub fn clear_all_bits(&mut self) {
        self.fill_words(0);
    }

    /// Sets `count` bits starting at `start` (`RtlSetBits`).
    ///
    /// Does nothing if `count` is zero or the range extends past the bitmap size.
    pub fn set_bits(&mut self, start: u32, count: u32) {
        self.write_span(start, count, true);
    }

    /// Clears `count` bits starting at `start` (`RtlClearBits`).
    ///
    /// Does nothing if `count` is zero or the range extends past the bitmap size.
    pub fn clear_bits(&mut self, start: u32, count: u32) {
        self.write_span(start, count, false);
    }

    /// Returns the value of bit `index` (`RtlCheckBit`).
    ///
    /// # Errors
    ///
    /// Returns [`BitmapError::IndexOutOfRange`] if `index` is at or past the bitmap size.
    pub fn test_bit(&self, index: u32) -> Result<bool, BitmapError> {
        if index >= self.size {
            return Err(BitmapError::IndexOutOfRange {
                index,
                size: self.size,
            });
        }
        Ok(self.covered(index, 1).any(|(word, mask)| word & mask != 0))
    }

    /// Returns whether all `count` bits from `start` are set (`RtlAreBitsSet`).
    ///
    /// Returns `false` if `count` is zero or the range extends past the bitmap size.
    pub fn are_bits_set(&self, start: u32, count: u32) -> bool {
        self.span_is(start, count, true)
    }

    /// Returns whether all `count` bits from `start` are clear (`RtlAreBitsClear`).
    ///
    /// Returns `false` if `count` is zero or the range extends past the bitmap size.
    pub fn are_bits_clear(&self, start: u32, count: u32) -> bool {
        self.span_is(start, count, false)
    }

    /// Finds `count` consecutive set bits (`RtlFindSetBits`).
    ///
    /// The search starts at `hint`. If it reaches the end without a match and `hint` was
    /// not zero, it restarts at 0 and stops at `hint`. The sum `hint + count` is computed
    /// in `u32` as in the C code, so it can wrap. The hint is replaced by 0 only if the
    /// wrapped sum exceeds the size.
    ///
    /// Returns the index of the first bit of the block, or `None` (`~0U` in C) if no
    /// block fits, `count` is zero, or `count` exceeds the size.
    pub fn find_set_bits(&self, count: u32, hint: u32) -> Option<u32> {
        self.find_block(count, hint, true)
    }

    /// Finds `count` consecutive clear bits (`RtlFindClearBits`).
    ///
    /// Search order and results are as in [`RtlBitMap::find_set_bits`].
    pub fn find_clear_bits(&self, count: u32, hint: u32) -> Option<u32> {
        self.find_block(count, hint, false)
    }

    /// Finds `count` consecutive set bits and clears them if found
    /// (`RtlFindSetBitsAndClear`).
    ///
    /// Returns the same value as [`RtlBitMap::find_set_bits`]. The bitmap is unchanged
    /// when `None` is returned.
    pub fn find_set_bits_and_clear(&mut self, count: u32, hint: u32) -> Option<u32> {
        let position = self.find_set_bits(count, hint);
        if let Some(start) = position {
            self.clear_bits(start, count);
        }
        position
    }

    /// Finds `count` consecutive clear bits and sets them if found
    /// (`RtlFindClearBitsAndSet`).
    ///
    /// Returns the same value as [`RtlBitMap::find_clear_bits`]. The bitmap is unchanged
    /// when `None` is returned.
    pub fn find_clear_bits_and_set(&mut self, count: u32, hint: u32) -> Option<u32> {
        let position = self.find_clear_bits(count, hint);
        if let Some(start) = position {
            self.set_bits(start, count);
        }
        position
    }

    /// Returns the number of set bits within the bitmap size (`RtlNumberOfSetBits`).
    ///
    /// Padding bits past the size are not counted.
    pub fn number_of_set_bits(&self) -> u32 {
        self.covered(0, self.size)
            .map(|(word, mask)| (word & mask).count_ones())
            .sum()
    }

    /// Returns the number of clear bits within the bitmap size (`RtlNumberOfClearBits`).
    pub fn number_of_clear_bits(&self) -> u32 {
        self.size - self.number_of_set_bits()
    }

    /// Finds the first run of set bits at or after `start` (`RtlFindNextForwardRunSet`).
    ///
    /// The run is clipped to the bitmap size. Returns `None` if `start` is at or past
    /// the size or no set bit is found.
    pub fn find_next_forward_run_set(&self, start: u32) -> Option<RtlBitmapRun> {
        self.next_forward_run(start, true)
    }

    /// Finds the first run of clear bits at or after `start` (`RtlFindNextForwardRunClear`).
    ///
    /// The run is clipped to the bitmap size. Returns `None` if `start` is at or past
    /// the size or no clear bit is found.
    pub fn find_next_forward_run_clear(&self, start: u32) -> Option<RtlBitmapRun> {
        self.next_forward_run(start, false)
    }

    /// Finds a run of set bits before `_start` (`RtlFindLastBackwardRunSet`).
    ///
    /// Wine's implementation is a stub that always reports no run, and this port does
    /// the same. It always returns `None`.
    pub fn find_last_backward_run_set(&self, _start: u32) -> Option<RtlBitmapRun> {
        None
    }

    /// Finds a run of clear bits before `_start` (`RtlFindLastBackwardRunClear`).
    ///
    /// Wine's implementation is a stub that always reports no run, and this port does
    /// the same. It always returns `None`.
    pub fn find_last_backward_run_clear(&self, _start: u32) -> Option<RtlBitmapRun> {
        None
    }

    /// Finds up to `count` runs of set bits (`RtlFindSetRuns`).
    ///
    /// With `longest` false, the first `count` runs in bit order are returned. With
    /// `longest` true, the `count` longest runs are kept. Once a run beyond the first
    /// `count` has been examined, the kept runs are sorted longest first, as Wine does.
    /// Runs of equal length may come out in any order. A run only replaces a kept run if
    /// it is strictly longer, so earlier runs win ties.
    ///
    /// Returns `None` if `count` is zero (`~0U` in C). Otherwise returns the runs found,
    /// which may be none.
    pub fn find_set_runs(&self, count: u32, longest: bool) -> Option<Vec<RtlBitmapRun>> {
        self.find_runs(count, longest, true)
    }

    /// Finds up to `count` runs of clear bits (`RtlFindClearRuns`).
    ///
    /// Selection and ordering are as in [`RtlBitMap::find_set_runs`].
    pub fn find_clear_runs(&self, count: u32, longest: bool) -> Option<Vec<RtlBitmapRun>> {
        self.find_runs(count, longest, false)
    }

    /// Finds the longest run of set bits (`RtlFindLongestRunSet`).
    ///
    /// Returns `None` if no set bit exists.
    pub fn find_longest_run_set(&self) -> Option<RtlBitmapRun> {
        self.find_runs(1, true, true)
            .and_then(|runs| runs.first().copied())
    }

    /// Finds the longest run of clear bits (`RtlFindLongestRunClear`).
    ///
    /// Returns `None` if no clear bit exists.
    pub fn find_longest_run_clear(&self) -> Option<RtlBitmapRun> {
        self.find_runs(1, true, false)
            .and_then(|runs| runs.first().copied())
    }

    fn word_count(&self) -> usize {
        word_count_for(self.size)
    }

    fn fill_words(&mut self, value: u32) {
        let count = self.word_count();
        for word in self.words.iter_mut().take(count) {
            *word = value;
        }
    }

    /// Yields `(word, mask)` pairs for the words that hold `[start, start + count)`.
    ///
    /// The caller must ensure `start + count` does not exceed the size.
    fn covered(&self, start: u32, count: u32) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.words
            .iter()
            .skip(first_word(start))
            .copied()
            .zip(span_masks(start, count))
    }

    fn write_span(&mut self, start: u32, count: u32, value: bool) {
        if !span_in_range(self.size, start, count) {
            return;
        }
        let first = first_word(start);
        for (word, mask) in self
            .words
            .iter_mut()
            .skip(first)
            .zip(span_masks(start, count))
        {
            if value {
                *word |= mask;
            } else {
                *word &= !mask;
            }
        }
    }

    fn span_is(&self, start: u32, count: u32, value: bool) -> bool {
        span_in_range(self.size, start, count)
            && self.covered(start, count).all(|(word, mask)| {
                let bits = if value { word } else { !word };
                (bits & mask) == mask
            })
    }

    /// Returns the first bit at or after `from` whose value is `value`, within the size.
    fn find_first(&self, from: u32, value: bool) -> Option<u32> {
        let head_index = from / WORD_BITS;
        let head_mask = u32::MAX << (from % WORD_BITS);
        let found = self
            .words
            .iter()
            .take(self.word_count())
            .zip(0_u32..)
            .skip(first_word(from))
            .find_map(|(&word, index)| {
                let bits = if value { word } else { !word };
                let usable = if index == head_index {
                    bits & head_mask
                } else {
                    bits
                };
                if usable == 0 {
                    None
                } else {
                    Some(index * WORD_BITS + usable.trailing_zeros())
                }
            });
        found.filter(|&position| position < self.size)
    }

    /// Returns the run of `value` bits that starts at the first such bit at or after
    /// `start`.
    fn next_run(&self, start: u32, value: bool) -> Option<RtlBitmapRun> {
        let starting_index = self.find_first(start, value)?;
        let end = self.find_first(starting_index, !value).unwrap_or(self.size);
        Some(RtlBitmapRun {
            starting_index,
            number_of_bits: end - starting_index,
        })
    }

    fn next_forward_run(&self, start: u32, value: bool) -> Option<RtlBitmapRun> {
        if start >= self.size {
            return None;
        }
        self.next_run(start, value)
    }

    fn find_block(&self, count: u32, hint: u32, value: bool) -> Option<u32> {
        if count == 0 || count > self.size {
            return None;
        }
        // Wine computes `hint + count` in ULONG arithmetic, so a hint near `u32::MAX`
        // wraps to a small sum that does not exceed the size. The hint then stays as
        // it is, and the search finds nothing. This is reproduced on purpose.
        let start = if hint.wrapping_add(count) > self.size {
            0
        } else {
            hint
        };
        let mut position = start;
        let mut end = self.size;
        // Non-zero while a wrap to the start is still pending. The wrapped pass stops at
        // the original hint, so it does not repeat the positions already searched.
        let mut wrap_end = start;
        while position < end {
            if self.span_is(position, count, value) {
                return Some(position);
            }
            if position == end - 1 && wrap_end != 0 {
                end = wrap_end;
                position = 0;
                wrap_end = 0;
            } else {
                position += 1;
            }
        }
        None
    }

    fn find_runs(&self, count: u32, longest: bool, value: bool) -> Option<Vec<RtlBitmapRun>> {
        if count == 0 {
            return None;
        }
        // Count is compared against `Vec::len`, so widen it once and do not preallocate
        // from it: a huge count must not reserve memory up front.
        let wanted = to_index(count);
        let mut runs: Vec<RtlBitmapRun> = Vec::new();
        let mut need_sort = true;
        let mut position = 0;
        while let Some(run) = self.next_run(position, value) {
            position = run.starting_index + run.number_of_bits;
            if longest && runs.len() == wanted {
                if need_sort {
                    runs.sort_by_key(|kept| Reverse(kept.number_of_bits));
                    need_sort = false;
                }
                match runs.split_last_mut() {
                    Some((shortest, others)) if run.number_of_bits > shortest.number_of_bits => {
                        *shortest = run;
                        // Sorting is only needed when the new run is longer than the
                        // runner-up. Otherwise the list is still sorted.
                        need_sort = others
                            .last()
                            .is_some_and(|runner_up| run.number_of_bits > runner_up.number_of_bits);
                    }
                    _ => {}
                }
            } else {
                runs.push(run);
                if !longest && runs.len() == wanted {
                    break;
                }
            }
        }
        Some(runs)
    }
}

/// Creates a bitmap of `size_in_bits` bits over the owned `buffer` (`RtlInitializeBitMap`).
///
/// Unlike Wine's pointer-based export, this safe model takes ownership of the buffer. Existing
/// buffer contents are preserved.
///
/// # Errors
///
/// Returns [`BitmapError::BufferTooSmall`] if `buffer` holds fewer than
/// `ceil(size_in_bits / 32)` words.
pub fn rtl_initialize_bitmap(
    buffer: Vec<u32>,
    size_in_bits: u32,
) -> Result<RtlBitMap, BitmapError> {
    RtlBitMap::initialize(buffer, size_in_bits)
}

/// Clears every bit in the words that cover `bitmap` (`RtlClearAllBits`).
///
/// Bits past the declared size in the final word are cleared, matching Wine.
pub fn rtl_clear_all_bits(bitmap: &mut RtlBitMap) {
    bitmap.clear_all_bits();
}

/// Sets every bit in the words that cover `bitmap` (`RtlSetAllBits`).
///
/// Bits past the declared size in the final word are set, matching Wine.
pub fn rtl_set_all_bits(bitmap: &mut RtlBitMap) {
    bitmap.set_all_bits();
}

/// Clears `count` bits starting at `start` in `bitmap` (`RtlClearBits`).
///
/// Does nothing if `count` is zero or the range extends past the bitmap size.
pub fn rtl_clear_bits(bitmap: &mut RtlBitMap, start: u32, count: u32) {
    bitmap.clear_bits(start, count);
}

/// Finds `count` consecutive clear bits beginning at or after `hint` (`RtlFindClearBits`).
///
/// Returns `None` when no block fits, corresponding to Wine's `~0U` sentinel.
#[must_use]
pub fn rtl_find_clear_bits(bitmap: &RtlBitMap, count: u32, hint: u32) -> Option<u32> {
    bitmap.find_clear_bits(count, hint)
}

/// Finds and sets `count` consecutive clear bits beginning at or after `hint`
/// (`RtlFindClearBitsAndSet`).
///
/// Returns `None` when no block fits, corresponding to Wine's `~0U` sentinel.
#[must_use]
pub fn rtl_find_clear_bits_and_set(bitmap: &mut RtlBitMap, count: u32, hint: u32) -> Option<u32> {
    bitmap.find_clear_bits_and_set(count, hint)
}

/// Finds the longest clear-bit run (`RtlFindLongestRunClear`).
///
/// Returns `None` when no clear run is found, matching Wine's zero-length result.
#[must_use]
pub fn rtl_find_longest_run_clear(bitmap: &RtlBitMap) -> Option<RtlBitmapRun> {
    bitmap.find_longest_run_clear()
}

/// Finds the longest set-bit run (`RtlFindLongestRunSet`).
///
/// Returns `None` when no set run is found, matching Wine's zero-length result.
#[must_use]
pub fn rtl_find_longest_run_set(bitmap: &RtlBitMap) -> Option<RtlBitmapRun> {
    bitmap.find_longest_run_set()
}

/// Finds the next clear-bit run at or after `start` (`RtlFindNextForwardRunClear`).
///
/// Returns `None` when no run is found, matching Wine's zero-length result.
#[must_use]
pub fn rtl_find_next_forward_run_clear(bitmap: &RtlBitMap, start: u32) -> Option<RtlBitmapRun> {
    bitmap.find_next_forward_run_clear(start)
}

/// Finds the next set-bit run at or after `start` (`RtlFindNextForwardRunSet`).
///
/// Returns `None` when no run is found, matching Wine's zero-length result.
#[must_use]
pub fn rtl_find_next_forward_run_set(bitmap: &RtlBitMap, start: u32) -> Option<RtlBitmapRun> {
    bitmap.find_next_forward_run_set(start)
}

/// Mirrors Wine's stubbed `RtlFindLastBackwardRunSet`, which always reports no run.
#[must_use]
pub fn rtl_find_last_backward_run_set(bitmap: &RtlBitMap, start: u32) -> Option<RtlBitmapRun> {
    bitmap.find_last_backward_run_set(start)
}

/// Mirrors Wine's stubbed `RtlFindLastBackwardRunClear`, which always reports no run.
#[must_use]
pub fn rtl_find_last_backward_run_clear(bitmap: &RtlBitMap, start: u32) -> Option<RtlBitmapRun> {
    bitmap.find_last_backward_run_clear(start)
}

/// Finds `count` consecutive set bits beginning at or after `hint` (`RtlFindSetBits`).
///
/// Returns `None` when no block fits, corresponding to Wine's `~0U` sentinel.
#[must_use]
pub fn rtl_find_set_bits(bitmap: &RtlBitMap, count: u32, hint: u32) -> Option<u32> {
    bitmap.find_set_bits(count, hint)
}

/// Finds and clears `count` consecutive set bits beginning at or after `hint`
/// (`RtlFindSetBitsAndClear`).
///
/// Returns `None` when no block fits, corresponding to Wine's `~0U` sentinel.
#[must_use]
pub fn rtl_find_set_bits_and_clear(bitmap: &mut RtlBitMap, count: u32, hint: u32) -> Option<u32> {
    bitmap.find_set_bits_and_clear(count, hint)
}

/// Finds up to `count` runs of set bits (`RtlFindSetRuns`).
///
/// Returns `None` for a zero count, corresponding to Wine's `~0U` sentinel. A valid search
/// with no matching runs returns `Some(vec![])`.
#[must_use]
pub fn rtl_find_set_runs(
    bitmap: &RtlBitMap,
    count: u32,
    longest: bool,
) -> Option<Vec<RtlBitmapRun>> {
    bitmap.find_set_runs(count, longest)
}

/// Finds up to `count` runs of clear bits (`RtlFindClearRuns`).
///
/// Returns `None` for a zero count, corresponding to Wine's `~0U` sentinel. A valid search
/// with no matching runs returns `Some(vec![])`.
#[must_use]
pub fn rtl_find_clear_runs(
    bitmap: &RtlBitMap,
    count: u32,
    longest: bool,
) -> Option<Vec<RtlBitmapRun>> {
    bitmap.find_clear_runs(count, longest)
}

/// Sets `count` bits starting at `start` in `bitmap` (`RtlSetBits`).
///
/// Does nothing if `count` is zero or the range extends past the bitmap size.
pub fn rtl_set_bits(bitmap: &mut RtlBitMap, start: u32, count: u32) {
    bitmap.set_bits(start, count);
}

/// Returns whether all `count` bits from `start` are set in `bitmap` (`RtlAreBitsSet`).
///
/// Returns `false` for a zero count or a range outside the bitmap. The bitmap is not modified.
#[must_use]
pub fn rtl_are_bits_set(bitmap: &RtlBitMap, start: u32, count: u32) -> bool {
    bitmap.are_bits_set(start, count)
}

/// Returns whether all `count` bits from `start` are clear in `bitmap` (`RtlAreBitsClear`).
///
/// Returns `false` for a zero count or a range outside the bitmap. The bitmap is not modified.
#[must_use]
pub fn rtl_are_bits_clear(bitmap: &RtlBitMap, start: u32, count: u32) -> bool {
    bitmap.are_bits_clear(start, count)
}

/// Returns the number of set bits in `bitmap` (`RtlNumberOfSetBits`).
///
/// Bits beyond the bitmap's declared size are not counted.
#[must_use]
pub fn rtl_number_of_set_bits(bitmap: &RtlBitMap) -> u32 {
    bitmap.number_of_set_bits()
}

/// Returns the number of clear bits in `bitmap` (`RtlNumberOfClearBits`).
///
/// Bits beyond the bitmap's declared size are not counted.
#[must_use]
pub fn rtl_number_of_clear_bits(bitmap: &RtlBitMap) -> u32 {
    bitmap.number_of_clear_bits()
}

/// Returns the position of the most significant set bit (`RtlFindMostSignificantBit`).
///
/// Returns `None` for zero, matching Wine's `-1` sentinel.
#[must_use]
pub fn rtl_find_most_significant_bit(value: u64) -> Option<u8> {
    find_most_significant_bit(value)
}

/// Returns the position of the least significant set bit (`RtlFindLeastSignificantBit`).
///
/// Returns `None` for zero, matching Wine's `-1` sentinel.
#[must_use]
pub fn rtl_find_least_significant_bit(value: u64) -> Option<u8> {
    find_least_significant_bit(value)
}

/// Returns the number of words needed for `size` bits.
fn word_count_for(size: u32) -> usize {
    to_index(size).div_ceil(32)
}

/// Returns the index of the word that holds `bit`.
fn first_word(bit: u32) -> usize {
    to_index(bit / WORD_BITS)
}

/// Widens a `u32` count or index to `usize`. Lossless: see the assertion above.
fn to_index(value: u32) -> usize {
    value as usize
}

/// Returns whether `[start, start + count)` is non-empty and lies inside `size`.
fn span_in_range(size: u32, start: u32, count: u32) -> bool {
    count != 0 && start < size && count <= size - start
}

/// Yields one mask per word touched by `[start, start + count)`, from the first word on.
///
/// The caller must ensure `start + count` does not exceed the size. A zero count yields
/// masks with no bits set, or nothing.
fn span_masks(start: u32, count: u32) -> impl Iterator<Item = u32> {
    let end = start + count;
    (start / WORD_BITS..end.div_ceil(WORD_BITS)).map(move |word| {
        let base = word * WORD_BITS;
        let low = start.saturating_sub(base);
        let high = end.saturating_sub(base).min(WORD_BITS);
        (u32::MAX >> (WORD_BITS - high)) & (u32::MAX << low)
    })
}

/// Returns the position of the most significant set bit of `value`
/// (`RtlFindMostSignificantBit`), or `None` if `value` is zero.
pub fn find_most_significant_bit(value: u64) -> Option<u8> {
    (0_u8..64).rev().find(|&bit| ((value >> bit) & 1) == 1)
}

/// Returns the position of the least significant set bit of `value`
/// (`RtlFindLeastSignificantBit`), or `None` if `value` is zero.
pub fn find_least_significant_bit(value: u64) -> Option<u8> {
    (0_u8..64).find(|&bit| ((value >> bit) & 1) == 1)
}
