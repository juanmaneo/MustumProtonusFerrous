//! Value operations of Wine's `basic_string<char>` and `basic_string<wchar_t>`.
use core::cmp::Ordering;

/// Wine's `npos` sentinel.
pub const NPOS: usize = usize::MAX;

/// Exceptions `_Xran` and `_Xlen`, represented without C++ unwinding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringError {
    OutOfRange,
    LengthError,
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for u8 {}
    impl Sealed for u16 {}
}

/// Code-unit operations needed by Wine's narrow and 16-bit strings.
/// Sealed to the two supported representations.
pub trait Unit: sealed::Sealed + Copy + Default + Eq {
    /// The inline buffer size, including the terminating zero.
    const BUFFER_SIZE: usize;
    /// Compare as `memcmp` does on little-endian Windows.
    fn memcmp(left: &[Self], right: &[Self]) -> Ordering;
}

impl Unit for u8 {
    const BUFFER_SIZE: usize = 16;
    fn memcmp(left: &[Self], right: &[Self]) -> Ordering {
        left.cmp(right)
    }
}

impl Unit for u16 {
    const BUFFER_SIZE: usize = 8;
    fn memcmp(left: &[Self], right: &[Self]) -> Ordering {
        left.iter()
            .flat_map(|c| c.to_le_bytes())
            .cmp(right.iter().flat_map(|c| c.to_le_bytes()))
    }
}

/// A length-delimited string, with Wine's *logical* `res` capacity (which may
/// differ from the Rust allocator's actual `Vec` capacity).
#[derive(Debug, Clone)]
pub struct BasicString<T: Unit> {
    data: Vec<T>,
    res: usize,
}

pub type NarrowString = BasicString<u8>;
pub type WideString = BasicString<u16>;

impl<T: Unit> Default for BasicString<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Unit> BasicString<T> {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            res: T::BUFFER_SIZE - 1,
        }
    }

    pub fn from_units(units: &[T]) -> Result<Self, StringError> {
        let mut result = Self::new();
        result.assign(units)?;
        Ok(result)
    }

    pub fn as_units(&self) -> &[T] {
        &self.data
    }
    pub fn len(&self) -> usize {
        self.data.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    pub fn capacity(&self) -> usize {
        self.res
    }

    // basic_string_*_grow / tidy, string.c:565-603. Allocation failure is
    // handled by Rust's allocator, rather than Wine's destructive OOM path.
    fn grow(&mut self, size: usize, trim: bool) {
        if self.res < size {
            let rounded = size | 0xf;
            let geometric = self.res.saturating_add(self.res / 2);
            self.res = if rounded / 3 < self.res / 2 {
                geometric
            } else {
                rounded
            };
        } else if trim && size < T::BUFFER_SIZE {
            self.res = T::BUFFER_SIZE - 1;
            self.data.truncate(size);
        } else if size == 0 {
            self.data.clear();
        }
    }

    pub fn clear(&mut self) {
        self.data.clear();
    }

    pub fn reserve(&mut self, size: usize) -> Result<(), StringError> {
        let len = self.len();
        if size == NPOS {
            return Err(StringError::LengthError);
        }
        if len <= size {
            self.grow(size, true);
        }
        Ok(())
    }

    pub fn assign(&mut self, units: &[T]) -> Result<(), StringError> {
        self.grow(units.len(), false);
        self.data.clear();
        self.data.extend_from_slice(units);
        Ok(())
    }

    pub fn assignn(&mut self, count: usize, unit: T) -> Result<(), StringError> {
        if count == NPOS {
            return Err(StringError::LengthError);
        }
        self.grow(count, false);
        self.data.clear();
        self.data.resize(count, unit);
        Ok(())
    }

    pub fn assign_substr(
        &mut self,
        other: &Self,
        pos: usize,
        count: usize,
    ) -> Result<(), StringError> {
        let slice = other.data.get(pos..).ok_or(StringError::OutOfRange)?;
        self.assign(&slice[..count.min(slice.len())])
    }

    /// The self-aliasing case of `assign_substr` (C pointer identity).
    pub fn assign_self_substr(&mut self, pos: usize, count: usize) -> Result<(), StringError> {
        let rest = self.len().checked_sub(pos).ok_or(StringError::OutOfRange)?;
        self.data.truncate(pos + count.min(rest));
        self.data.drain(..pos);
        Ok(())
    }

    pub fn erase(&mut self, pos: usize, count: usize) -> Result<(), StringError> {
        let rest = self.len().checked_sub(pos).ok_or(StringError::OutOfRange)?;
        self.data.drain(pos..pos + count.min(rest));
        Ok(())
    }

    pub fn append(&mut self, units: &[T]) -> Result<(), StringError> {
        let len = self.len();
        let size = len
            .checked_add(units.len())
            .filter(|&n| n != NPOS)
            .ok_or(StringError::LengthError)?;
        self.grow(size, false);
        self.data.extend_from_slice(units);
        Ok(())
    }

    pub fn append_substr(
        &mut self,
        other: &Self,
        pos: usize,
        count: usize,
    ) -> Result<(), StringError> {
        let slice = other.data.get(pos..).ok_or(StringError::OutOfRange)?;
        self.append(&slice[..count.min(slice.len())])
    }

    pub fn append_self_substr(&mut self, pos: usize, count: usize) -> Result<(), StringError> {
        let rest = self.len().checked_sub(pos).ok_or(StringError::OutOfRange)?;
        let count = count.min(rest);
        let size = self
            .len()
            .checked_add(count)
            .filter(|&n| n != NPOS)
            .ok_or(StringError::LengthError)?;
        self.grow(size, false);
        self.data.extend_from_within(pos..pos + count);
        Ok(())
    }

    pub fn appendn(&mut self, count: usize, unit: T) -> Result<(), StringError> {
        let size = self
            .len()
            .checked_add(count)
            .filter(|&n| n != NPOS)
            .ok_or(StringError::LengthError)?;
        self.grow(size, false);
        self.data.resize(size, unit);
        Ok(())
    }

    pub fn compare_substr(
        &self,
        pos: usize,
        count: usize,
        other: &[T],
    ) -> Result<i32, StringError> {
        let slice = self.data.get(pos..).ok_or(StringError::OutOfRange)?;
        let slice = &slice[..count.min(slice.len())];
        Ok(compare_units(slice, other))
    }

    pub fn compare_substr_substr(
        &self,
        pos: usize,
        count: usize,
        other: &Self,
        off: usize,
        len: usize,
    ) -> Result<i32, StringError> {
        let slice = other.data.get(off..).ok_or(StringError::OutOfRange)?;
        self.compare_substr(pos, count, &slice[..len.min(slice.len())])
    }

    pub fn compare(&self, other: &Self) -> i32 {
        compare_units(&self.data, &other.data)
    }

    pub fn find(&self, needle: &[T], pos: usize) -> usize {
        if needle.is_empty() {
            return if pos <= self.len() { pos } else { NPOS };
        }
        if pos >= self.len() || needle.len() > self.len() {
            return NPOS;
        }
        self.data[pos..]
            .windows(needle.len())
            .position(|window| window == needle)
            .map_or(NPOS, |index| pos + index)
    }

    pub fn rfind(&self, needle: &[T], pos: usize) -> usize {
        if needle.is_empty() {
            return pos.min(self.len());
        }
        if needle.len() > self.len() {
            return NPOS;
        }
        self.data[..pos.min(self.len() - needle.len()) + needle.len()]
            .windows(needle.len())
            .rposition(|window| window == needle)
            .unwrap_or(NPOS)
    }

    pub fn find_first_of(&self, set: &[T], off: usize) -> usize {
        self.data
            .get(off..)
            .and_then(|slice| slice.iter().position(|c| set.contains(c)))
            .map_or(NPOS, |index| off + index)
    }
    pub fn find_first_not_of(&self, set: &[T], off: usize) -> usize {
        self.data
            .get(off..)
            .and_then(|slice| slice.iter().position(|c| !set.contains(c)))
            .map_or(NPOS, |index| off + index)
    }
    pub fn find_last_of(&self, set: &[T], off: usize) -> usize {
        if self.is_empty() {
            return NPOS;
        }
        self.data[..=off.min(self.len() - 1)]
            .iter()
            .rposition(|c| set.contains(c))
            .unwrap_or(NPOS)
    }
    pub fn find_last_not_of(&self, set: &[T], off: usize) -> usize {
        if self.is_empty() {
            return NPOS;
        }
        self.data[..=off.min(self.len() - 1)]
            .iter()
            .rposition(|c| !set.contains(c))
            .unwrap_or(NPOS)
    }

    pub fn at(&self, pos: usize) -> Result<T, StringError> {
        self.data.get(pos).copied().ok_or(StringError::OutOfRange)
    }

    pub fn replace(&mut self, off: usize, count: usize, source: &[T]) -> Result<(), StringError> {
        self.replace_iter(off, count, source.len(), source.iter().copied())
    }

    fn replace_iter(
        &mut self,
        off: usize,
        count: usize,
        source_len: usize,
        source: impl IntoIterator<Item = T>,
    ) -> Result<(), StringError> {
        let rest = self.len().checked_sub(off).ok_or(StringError::OutOfRange)?;
        let end = off + count.min(rest);
        let new_size = self.len() - (end - off);
        let new_size = new_size
            .checked_add(source_len)
            .filter(|&n| n != NPOS)
            .ok_or(StringError::LengthError)?;
        if source_len > end - off {
            self.grow(new_size, false);
        }
        self.data.splice(off..end, source);
        Ok(())
    }

    pub fn replace_self(
        &mut self,
        off: usize,
        count: usize,
        src_off: usize,
        src_len: usize,
    ) -> Result<(), StringError> {
        let src = self.data.get(src_off..).ok_or(StringError::OutOfRange)?;
        let source_len = src_len.min(src.len());
        let source = src[..source_len].to_vec();
        self.replace_iter(off, count, source_len, source)
    }

    pub fn replace_ch(
        &mut self,
        off: usize,
        count: usize,
        n: usize,
        unit: T,
    ) -> Result<(), StringError> {
        let rest = self.len().checked_sub(off).ok_or(StringError::OutOfRange)?;
        let end = off + count.min(rest);
        let size = (self.len() - (end - off))
            .checked_add(n)
            .filter(|&size| size != NPOS)
            .ok_or(StringError::LengthError)?;
        if n > end - off {
            self.grow(size, false);
        }
        self.data.splice(off..end, core::iter::repeat_n(unit, n));
        Ok(())
    }
    pub fn insert(&mut self, off: usize, source: &[T]) -> Result<(), StringError> {
        self.replace(off, 0, source)
    }
    pub fn resize(&mut self, size: usize, unit: T) -> Result<(), StringError> {
        if size <= self.len() {
            self.erase(size, NPOS)
        } else {
            self.appendn(size - self.len(), unit)
        }
    }
    pub fn substr(&self, off: usize, count: usize) -> Result<Self, StringError> {
        let slice = self.data.get(off..).ok_or(StringError::OutOfRange)?;
        Self::from_units(&slice[..count.min(slice.len())])
    }
    /// Returns the number of requested units even when the destination is too short,
    /// as in Wine's `_Copy_s` (the destination is zeroed on failure).
    pub fn copy_s(&self, dest: &mut [T], count: usize, off: usize) -> Result<usize, StringError> {
        let src = self.data.get(off..).ok_or(StringError::OutOfRange)?;
        let n = count.min(src.len());
        if dest.len() >= n {
            dest[..n].copy_from_slice(&src[..n]);
        } else {
            dest.fill(T::default());
        }
        Ok(n)
    }
    pub fn swap(&mut self, other: &mut Self) {
        core::mem::swap(self, other);
    }

    pub fn concat(&self, right: &[T]) -> Result<Self, StringError> {
        let mut result = Self::from_units(&self.data)?;
        result.append(right)?;
        Ok(result)
    }

    pub fn concat_ch(&self, right: T) -> Result<Self, StringError> {
        self.concat(&[right])
    }
}

fn compare_units<T: Unit>(left: &[T], right: &[T]) -> i32 {
    let common = left.len().min(right.len());
    match T::memcmp(&left[..common], &right[..common]).then_with(|| left.len().cmp(&right.len())) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

impl<T: Unit> PartialEq for BasicString<T> {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}
impl<T: Unit> Eq for BasicString<T> {}
impl<T: Unit> PartialOrd for BasicString<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T: Unit> Ord for BasicString<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.compare(other) {
            -1 => Ordering::Less,
            0 => Ordering::Equal,
            _ => Ordering::Greater,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NarrowString;

    #[test]
    fn append_self_substr_uses_original_units() {
        let mut value = NarrowString::from_units(b"abcdef").unwrap();

        value.append_self_substr(1, 3).unwrap();

        assert_eq!(value.as_units(), b"abcdefbcd");
    }

    #[test]
    fn replace_self_uses_original_units_for_overlapping_ranges() {
        let mut value = NarrowString::from_units(b"abcdef").unwrap();

        value.replace_self(2, 2, 1, 4).unwrap();

        assert_eq!(value.as_units(), b"abbcdeef");
    }
}
