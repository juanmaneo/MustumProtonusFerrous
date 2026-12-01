//! `char_traits<char>` and `char_traits<wchar_t>` from Wine's `string.c`.
//! Slices supply pointer bounds; positions replace returned pointers.
use crate::string::Unit;
use core::{cmp::Ordering, ops::Range};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraitsError {
    /// `_Copy_s`'s `ERANGE` (the destination has been zeroed).
    Range,
    /// An invalid source range, not representable safely by the C API.
    OutOfRange,
}

pub trait CharTraits: Unit {
    type Int: Copy + Default + PartialEq;
    const EOF: Self::Int;
    fn less(left: Self, right: Self) -> bool;
    fn to_char(value: Self::Int) -> Self;
    fn to_int(value: Self) -> Self::Int;
}

impl CharTraits for u8 {
    type Int = i32;
    const EOF: i32 = -1;
    fn less(left: Self, right: Self) -> bool {
        (left as i8) < (right as i8)
    }
    fn to_char(value: i32) -> Self {
        value as u8
    }
    fn to_int(value: Self) -> i32 {
        value as i32
    }
}

impl CharTraits for u16 {
    type Int = u16;
    const EOF: u16 = 0xffff;
    fn less(left: Self, right: Self) -> bool {
        left < right
    }
    fn to_char(value: u16) -> Self {
        value
    }
    fn to_int(value: Self) -> u16 {
        value
    }
}

pub fn assign<T: Unit>(dest: &mut T, source: T) {
    *dest = source;
}
pub fn equal<T: Unit>(left: T, right: T) -> bool {
    left == right
}
pub fn eq_int<T: CharTraits>(left: T::Int, right: T::Int) -> bool {
    left == right
}
pub fn not_eof<T: CharTraits>(value: T::Int) -> T::Int {
    if value == T::EOF {
        T::Int::default()
    } else {
        value
    }
}
pub fn length<T: Unit>(source: &[T]) -> usize {
    source
        .iter()
        .position(|c| *c == T::default())
        .unwrap_or(source.len())
}
pub fn find<T: Unit>(source: &[T], unit: T) -> Option<usize> {
    source.iter().position(|c| *c == unit)
}
pub fn compare<T: Unit>(left: &[T], right: &[T], count: usize) -> Result<i32, TraitsError> {
    let left = left.get(..count).ok_or(TraitsError::OutOfRange)?;
    let right = right.get(..count).ok_or(TraitsError::OutOfRange)?;
    Ok(sign(T::memcmp(left, right)))
}

/// Unlike `wchar_t`, Wine's `unsigned short` specialization compares units,
/// not their byte representations. Its other value operations match `u16`.
pub fn compare_unsigned_short(
    left: &[u16],
    right: &[u16],
    count: usize,
) -> Result<i32, TraitsError> {
    let left = left.get(..count).ok_or(TraitsError::OutOfRange)?;
    let right = right.get(..count).ok_or(TraitsError::OutOfRange)?;
    Ok(sign(left.cmp(right)))
}
fn sign(order: Ordering) -> i32 {
    match order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Copies exactly `source.len()` units, without appending a terminator.
pub fn copy_s<T: Unit>(dest: &mut [T], source: &[T]) -> Result<(), TraitsError> {
    if source.len() > dest.len() {
        dest.fill(T::default());
        return Err(TraitsError::Range);
    }
    dest[..source.len()].copy_from_slice(source);
    Ok(())
}

/// Overlap-safe `move`/`_Move_s`. Bad ranges leave the buffer unchanged,
/// as `memmove_s` does (unlike `memcpy_s`, it does not zero on failure).
pub fn move_within<T: Unit>(
    buffer: &mut [T],
    source: Range<usize>,
    dest: usize,
) -> Result<(), TraitsError> {
    let count = source
        .end
        .checked_sub(source.start)
        .ok_or(TraitsError::OutOfRange)?;
    if source.end > buffer.len() {
        return Err(TraitsError::OutOfRange);
    }
    if dest > buffer.len() || count > buffer.len() - dest {
        return Err(TraitsError::Range);
    }
    buffer.copy_within(source, dest);
    Ok(())
}
pub fn assignn<T: Unit>(dest: &mut [T], unit: T) {
    dest.fill(unit);
}
