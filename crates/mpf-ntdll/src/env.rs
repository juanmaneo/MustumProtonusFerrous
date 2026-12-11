//! Safe model of the pure parts of `dlls/ntdll/env.c`: the environment block
//! and the variable query, set and expansion rules.
//!
//! An environment block is a sequence of `NAME=VALUE` UTF-16 entries. Each
//! entry ends with a NUL unit, and one extra NUL ends the block.
//!
//! Port notes:
//! - The C pointer block becomes [`Environment`], which owns a `Vec<u16>`.
//!   A mutation builds the new block first and replaces the old one only on
//!   success, so a failed [`Environment::set_variable`] leaves the block
//!   unchanged. Growing and shrinking the `Vec` replaces C's heap resizing.
//! - The PEB lock that C takes around each call is not modelled. `&mut self`
//!   gives exclusive access and `&self` gives shared read access.
//! - C out-parameters become return values. `RtlQueryEnvironmentVariable_U`
//!   wraps the value's byte length to 16 bits before checking the buffer or
//!   copying; `RtlQueryEnvironmentVariable` uses the full length. On
//!   `BufferTooSmall`, the `_U` form reports its wrapped value length in units,
//!   while the counted form reports the full value length plus the NUL.
//! - `RtlExpandEnvironmentStrings` returns the total length in units, including
//!   the terminating NUL. [`Environment::expand_strings`] returns that total in
//!   both the `Ok` and `Err` cases. The `_U` form also rejects totals above
//!   `UNICODE_STRING_MAX_CHARS`.
//! - NTSTATUS values come from [`crate::ntstatus`] through [`EnvError::status`].
//!
//! Deviations from Wine:
//! - [`Environment::set_variable`] with `Some(&[])` stores `NAME=`, which is
//!   what `RtlSetEnvironmentVariable` does. Only `None` removes a variable.
//!   Wine's kernel32 layer may map an empty value to removal, but `env.c` does
//!   not.
//! - Names that contain NUL are rejected with [`EnvError::InvalidName`], and
//!   values that contain NUL are rejected with [`EnvError::InvalidValue`].
//!   Wine would write the NUL into the block and corrupt it.
//! - Name matching applies Rust's uppercase mapping to each UTF-16 unit and
//!   accepts only a single result that fits in one `u16`. This covers more
//!   mappings than the small RTL model, but is not Wine 11.22's NLS table, so
//!   exact mappings can differ. Processing units independently does not combine
//!   surrogate pairs or apply expanding mappings.
//! - [`block_length`] and [`Environment::from_units`] stop at the first empty
//!   entry. Any units after that point are ignored.
//!
//! # Out of scope
//! - Reading the process environment. This covers the `NULL` environment
//!   argument and `Peb->ProcessParameters->Environment`, because both need the
//!   live PEB. Callers pass a block explicitly.
//! - `RtlAcquirePebLock` and `RtlReleasePebLock`. They serialize access to the
//!   PEB, and `&mut self` replaces them here.
//! - `RtlCreateEnvironment(inherit = TRUE)`, which copies the process
//!   environment. Use [`Environment::new`] or [`Environment::from_units`]
//!   instead.
//! - `RtlSetCurrentEnvironment` and the PEB `EnvironmentSize` update. They
//!   change process state.
//! - `RtlDestroyEnvironment`. `Drop` frees the block.
//! - Heap-size tracking and in-place reallocation (`RtlSizeHeap`,
//!   `RtlAllocateHeap`). `Vec` manages memory, and [`EnvError::NoMemory`]
//!   covers only a failed reservation.
//! - `set_wow64_environment` and `get_machine_name`. They read loader and
//!   registry state at process startup to set the WOW64 variables.
//! - `RtlCreateProcessParameters(Ex)`, `RtlNormalizeProcessParams`,
//!   `RtlDeNormalizeProcessParams`, `RtlDestroyProcessParameters`,
//!   `init_user_process_params`, `alloc_process_params` and
//!   `append_unicode_string`. They build the process-parameter block in the
//!   process heap, which has no safe model here.

use std::fmt;
use std::ops::Range;

use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_1,
    STATUS_NO_MEMORY, STATUS_VARIABLE_NOT_FOUND,
};

/// `UNICODE_STRING_MAX_CHARS` from target/wine/include/winnt.h:912.
const UNICODE_STRING_MAX_CHARS: usize = 32767;
const NUL: u16 = 0;
const EQUALS: u16 = b'=' as u16;
const PERCENT: u16 = b'%' as u16;

/// Failure of an environment operation. [`EnvError::status`] gives the
/// NTSTATUS that ntdll returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvError {
    /// The variable name is empty.
    EmptyName,
    /// The name has `=` after its first unit, or it contains NUL.
    InvalidName,
    /// The value contains NUL.
    InvalidValue,
    /// No variable with that name is defined.
    VariableNotFound,
    /// The output buffer is too small. `required` is the length in units that
    /// the caller needs for the output, with the NUL when the operation counts it.
    BufferTooSmall { required: usize },
    /// Reserving memory for the new block failed.
    NoMemory,
    /// The block is not terminated by an empty entry.
    MalformedBlock,
}

impl EnvError {
    /// Returns the NTSTATUS that ntdll reports for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::EmptyName => STATUS_INVALID_PARAMETER_1,
            Self::InvalidName | Self::InvalidValue | Self::MalformedBlock => {
                STATUS_INVALID_PARAMETER
            }
            Self::VariableNotFound => STATUS_VARIABLE_NOT_FOUND,
            Self::BufferTooSmall { .. } => STATUS_BUFFER_TOO_SMALL,
            Self::NoMemory => STATUS_NO_MEMORY,
        }
    }
}

impl fmt::Display for EnvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => f.write_str("variable name is empty"),
            Self::InvalidName => {
                f.write_str("variable name has '=' after its first character or contains NUL")
            }
            Self::InvalidValue => f.write_str("variable value contains NUL"),
            Self::VariableNotFound => f.write_str("variable not found"),
            Self::BufferTooSmall { required } => {
                write!(f, "buffer too small: {required} units required")
            }
            Self::NoMemory => f.write_str("out of memory"),
            Self::MalformedBlock => f.write_str("environment block is not terminated"),
        }
    }
}

impl std::error::Error for EnvError {}

/// An environment block that can be queried, changed and expanded.
///
/// The block always holds the entries followed by the terminating NUL, so the
/// invariant is that it is well formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    block: Vec<u16>,
}

impl Default for Environment {
    fn default() -> Self {
        Self::new()
    }
}

impl Environment {
    /// Creates an empty environment that holds only the terminator.
    ///
    /// Equivalent to `RtlCreateEnvironment(FALSE, ...)`.
    pub fn new() -> Self {
        Self { block: vec![NUL] }
    }

    /// Copies a block from its units. The block ends at the first empty entry,
    /// and any units after it are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::MalformedBlock`] if no empty entry terminates the
    /// block, and [`EnvError::NoMemory`] if the copy cannot be reserved.
    pub fn from_units(units: &[u16]) -> Result<Self, EnvError> {
        let len = block_length(units)?;
        let mut block = reserve_units(len)?;
        block.extend_from_slice(units.get(..len).ok_or(EnvError::MalformedBlock)?);
        Ok(Self { block })
    }

    /// Returns the block units, including the terminating empty entry.
    pub fn as_units(&self) -> &[u16] {
        &self.block
    }

    /// Copies the value of `name` into `value`, as `RtlQueryEnvironmentVariable_U`
    /// does. The name matches case-insensitively.
    ///
    /// Returns the value length in units, without the NUL, after wrapping its
    /// byte length to 16 bits (the unit length is modulo 32,768). On success,
    /// copies that many units and one extra unit when there is room. Normally
    /// the extra unit is the terminating NUL; if the length wrapped, it is
    /// another unit from the stored value, not a synthetic terminator.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::VariableNotFound`] if `name` is empty or not
    /// defined. Returns [`EnvError::BufferTooSmall`] with `required` set to the
    /// wrapped value length if `value` cannot hold that prefix. In that case
    /// nothing is written.
    pub fn query_variable_unicode(
        &self,
        name: &[u16],
        value: &mut [u16],
    ) -> Result<usize, EnvError> {
        let text = find_value(&self.block, name).ok_or(EnvError::VariableNotFound)?;
        // Wine assigns the byte length to a USHORT before the comparison and
        // copy, so overflow changes both the required size and the copied prefix.
        let length = text.len() % (UNICODE_STRING_MAX_CHARS + 1);
        if length > value.len() {
            return Err(EnvError::BufferTooSmall { required: length });
        }
        let copy_length = value.len().min(length + 1);
        write_with_terminator(&mut value[..copy_length], text);
        Ok(length)
    }

    /// Copies the value of `name` into `value`, as `RtlQueryEnvironmentVariable`
    /// does. The name matches case-insensitively, and `value.len()` is the
    /// buffer length.
    ///
    /// On success the value is written, followed by a NUL when there is room.
    /// Returns the value length in units, without the NUL.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::VariableNotFound`] if `name` is empty or not
    /// defined. Returns [`EnvError::BufferTooSmall`] with `required` set to the
    /// value length plus one if `value` cannot hold the value. In that case
    /// nothing is written.
    pub fn query_variable(&self, name: &[u16], value: &mut [u16]) -> Result<usize, EnvError> {
        let text = find_value(&self.block, name).ok_or(EnvError::VariableNotFound)?;
        if text.len() > value.len() {
            return Err(EnvError::BufferTooSmall {
                required: text.len() + 1,
            });
        }
        write_with_terminator(value, text);
        Ok(text.len())
    }

    /// Sets, replaces or removes a variable, as `RtlSetEnvironmentVariable` does.
    ///
    /// The name matches case-insensitively. A replacement keeps the entry's
    /// position and takes the new name's case. A new variable is appended
    /// before the terminator. `value` of `None` removes the variable, and
    /// removing a missing variable succeeds. On error the block is unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::EmptyName`] if `name` is empty, and
    /// [`EnvError::InvalidName`] if `name` has `=` after its first unit or
    /// contains NUL. Returns [`EnvError::InvalidValue`] if `value` contains
    /// NUL, and [`EnvError::NoMemory`] if the new block cannot be reserved.
    pub fn set_variable(&mut self, name: &[u16], value: Option<&[u16]>) -> Result<(), EnvError> {
        validate_name(name)?;
        if value.is_some_and(|text| text.contains(&NUL)) {
            return Err(EnvError::InvalidValue);
        }
        let found = find_entry(&self.block, name);
        let (span, entry) = match (found, value) {
            (None, None) => return Ok(()),
            (Some(span), None) => (span.start..span.end + 1, Vec::new()),
            (Some(span), Some(text)) => (span, assignment(name, text)?),
            (None, Some(text)) => {
                let end = self
                    .block
                    .len()
                    .checked_sub(1)
                    .ok_or(EnvError::MalformedBlock)?;
                let mut entry = assignment(name, text)?;
                entry.push(NUL);
                (end..end, entry)
            }
        };
        self.block = splice(&self.block, span, &entry)?;
        Ok(())
    }

    /// Expands `%NAME%` references in `src` into `dst`, as
    /// `RtlExpandEnvironmentStrings` does.
    ///
    /// A reference to an undefined name is copied unchanged, and an unclosed
    /// `%` is copied to the end of `src`. The output is truncated at
    /// `dst.len()` units. A NUL is written after the output when there is room.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::BufferTooSmall`] with `required` set to the total
    /// length in units, including the NUL, if the output does not fit. `dst`
    /// still receives the truncated output.
    pub fn expand_strings(&self, src: &[u16], dst: &mut [u16]) -> Result<usize, EnvError> {
        let (total, fits) = expand_units(&self.block, src, dst);
        if fits {
            Ok(total)
        } else {
            Err(EnvError::BufferTooSmall { required: total })
        }
    }

    /// Expands `src` into `dst`, as `RtlExpandEnvironmentStrings_U` does. The
    /// rules match [`Environment::expand_strings`].
    ///
    /// Returns the total length in units, including the NUL. The `UNICODE_STRING`
    /// length of the result is that total minus one.
    ///
    /// # Errors
    ///
    /// Returns [`EnvError::BufferTooSmall`] with `required` set to the total
    /// length in units if the output does not fit, or if the total is larger
    /// than `UNICODE_STRING_MAX_CHARS`. `dst` still receives the truncated output.
    pub fn expand_strings_unicode(&self, src: &[u16], dst: &mut [u16]) -> Result<usize, EnvError> {
        let (total, fits) = expand_units(&self.block, src, dst);
        if fits && total <= UNICODE_STRING_MAX_CHARS {
            Ok(total)
        } else {
            Err(EnvError::BufferTooSmall { required: total })
        }
    }
}

/// Returns the length in units of an environment block, including the
/// terminating empty entry. This is `get_env_length` in `env.c`.
///
/// # Errors
///
/// Returns [`EnvError::MalformedBlock`] if no empty entry terminates the block.
pub fn block_length(block: &[u16]) -> Result<usize, EnvError> {
    let mut start = 0;
    for entry in block.split(|&c| c == NUL) {
        if entry.is_empty() {
            return if start < block.len() {
                Ok(start + 1)
            } else {
                Err(EnvError::MalformedBlock)
            };
        }
        start += entry.len() + 1;
    }
    Err(EnvError::MalformedBlock)
}

/// Returns the span of the first entry whose name matches `name`, excluding
/// the entry's NUL.
fn find_entry(block: &[u16], name: &[u16]) -> Option<Range<usize>> {
    let mut start = 0;
    for entry in block.split(|&c| c == NUL) {
        if entry.is_empty() {
            return None;
        }
        let end = start + entry.len();
        if matches_name(entry, name) {
            return Some(start..end);
        }
        start = end + 1;
    }
    None
}

/// Returns the value of the first entry whose name matches `name`.
fn find_value<'a>(block: &'a [u16], name: &[u16]) -> Option<&'a [u16]> {
    let span = find_entry(block, name)?;
    block.get(span)?.get(name.len() + 1..)
}

/// Tests one entry against `name`. The entry's name must be exactly `name`
/// (case-insensitive), followed by `=`, and `name` must contain no `=` past
/// its first unit. This mirrors `ENV_FindVariable`.
fn matches_name(entry: &[u16], name: &[u16]) -> bool {
    if name.is_empty() {
        return false;
    }
    match entry.split_at_checked(name.len()) {
        Some((head, [EQUALS, ..])) => {
            names_equal(head, name) && head.iter().skip(1).all(|&c| c != EQUALS)
        }
        _ => false,
    }
}

fn names_equal(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(&x, &y)| environment_upcase_char(x) == environment_upcase_char(y))
}

/// Applies Rust's uppercase mapping to one UTF-16 code unit, accepting only a
/// single result that fits in one `u16`. Wine compares each WCHAR through its
/// NLS upcase table, whose exact mappings can differ from Rust's Unicode data.
fn environment_upcase_char(unit: u16) -> u16 {
    let Some(character) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let mut uppercase = character.to_uppercase();
    let Some(mapped) = uppercase.next() else {
        return unit;
    };
    if uppercase.next().is_some() {
        return unit;
    }

    match u16::try_from(u32::from(mapped)) {
        Ok(mapped_unit) => mapped_unit,
        Err(_) => unit,
    }
}

fn validate_name(name: &[u16]) -> Result<(), EnvError> {
    if name.is_empty() {
        return Err(EnvError::EmptyName);
    }
    if name.contains(&NUL) || name.iter().skip(1).any(|&c| c == EQUALS) {
        return Err(EnvError::InvalidName);
    }
    Ok(())
}

/// Builds `NAME=VALUE` without the terminating NUL.
fn assignment(name: &[u16], value: &[u16]) -> Result<Vec<u16>, EnvError> {
    let mut entry = reserve_units(name.len() + 1 + value.len())?;
    entry.extend_from_slice(name);
    entry.push(EQUALS);
    entry.extend_from_slice(value);
    Ok(entry)
}

/// Returns `block` with `span` replaced by `insert`. The result is built in a
/// new `Vec`, so the caller's block is unchanged if reserving fails.
fn splice(block: &[u16], span: Range<usize>, insert: &[u16]) -> Result<Vec<u16>, EnvError> {
    let head = block.get(..span.start).ok_or(EnvError::MalformedBlock)?;
    let tail = block.get(span.end..).ok_or(EnvError::MalformedBlock)?;
    let mut out = reserve_units(head.len() + insert.len() + tail.len())?;
    out.extend_from_slice(head);
    out.extend_from_slice(insert);
    out.extend_from_slice(tail);
    Ok(out)
}

fn reserve_units(capacity: usize) -> Result<Vec<u16>, EnvError> {
    let mut units = Vec::new();
    units
        .try_reserve_exact(capacity)
        .map_err(|_| EnvError::NoMemory)?;
    Ok(units)
}

/// Writes `text` and then a NUL into `dst`, stopping at the end of `dst`.
fn write_with_terminator(dst: &mut [u16], text: &[u16]) {
    for (slot, unit) in dst
        .iter_mut()
        .zip(text.iter().copied().chain(std::iter::once(NUL)))
    {
        *slot = unit;
    }
}

/// Writes `units` into `dst` starting at `at`, stopping at the end of `dst`.
fn write_units(dst: &mut [u16], at: usize, units: &[u16]) {
    for (slot, &unit) in dst.iter_mut().skip(at).zip(units) {
        *slot = unit;
    }
}

/// Writes one unit at `at`. The callers keep `at` inside `dst`: the output
/// position plus the remaining count is always the length of `dst`.
fn set_unit(dst: &mut [u16], at: usize, unit: u16) {
    if let Some(slot) = dst.get_mut(at) {
        *slot = unit;
    }
}

/// Core of `RtlExpandEnvironmentStrings`. Returns the total length in units,
/// including the NUL, and whether the output, with its NUL, fits in `dst`.
///
/// `count` is the space still free in `dst`. `written` is the output position.
/// `count` and `written` are not the same: `count` shrinks by the clamped
/// length of each piece, and `written` grows by the copied length. The two
/// are kept separate as in the C code, because they can differ when a piece
/// is truncated.
fn expand_units(block: &[u16], src: &[u16], dst: &mut [u16]) -> (usize, bool) {
    let mut count = dst.len();
    let mut written = 0;
    let mut total = 1;
    let mut rest = src;
    while let Some((&first, after_first)) = rest.split_first() {
        let (text, mut len, mut copy, consumed) = if first != PERCENT {
            let literal = rest
                .iter()
                .position(|&c| c == PERCENT)
                .unwrap_or(rest.len());
            (&rest[..literal], literal, literal, literal)
        } else if let Some(index) = after_first.iter().position(|&c| c == PERCENT) {
            let end = index + 1;
            match find_value(block, &rest[1..end]) {
                Some(value) => {
                    let copy_len = if count <= value.len() { 0 } else { value.len() };
                    if count > 0 {
                        // C writes this NUL first, so it is observable when the
                        // value is then not copied (for example, when it does not fit).
                        set_unit(dst, written + copy_len, NUL);
                    }
                    (value, value.len(), copy_len, end + 1)
                }
                None => (&rest[..=end], end + 1, end + 1, end + 1),
            }
        } else {
            (rest, rest.len(), rest.len(), rest.len())
        };
        total += len;
        if count > 0 {
            len = len.min(count);
            if count <= copy {
                copy = count - 1;
            }
            write_units(dst, written, &text[..copy]);
            count -= len;
            written += copy;
        }
        rest = &rest[consumed..];
    }
    if count > 0 {
        set_unit(dst, written, NUL);
    }
    (total, count > 0)
}
