//! `ExpandEnvironmentStringsForUserW` from Wine's `dlls/userenv/userenv_main.c`.
//!
//! Wine ignores the token and returns the result of kernelbase's
//! `ExpandEnvironmentStringsW`, which expands `%VAR%` against the environment
//! block through `RtlExpandEnvironmentStrings_U`.

use mpf_winbrand::{expand_environment_strings, STATUS_SUCCESS};

use crate::UNICODE_STRING_MAX_CHARS;

/// Outcome of expanding into a buffer of the caller's size.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Expansion {
    /// Buffer contents up to its first NUL. A buffer that is too small may
    /// hold no NUL, in which case this is empty or partial.
    pub text: Vec<u16>,
    /// Expansion length in characters, including the NUL. Wine returns this
    /// value as the `BOOL` result, even when the buffer is too small.
    pub required: usize,
    /// Whether the whole expansion, with its NUL, fit in the buffer.
    pub complete: bool,
}

/// Expands `%VAR%` references in `src` against the environment block `env`,
/// the way `ExpandEnvironmentStringsForUserW` does. `capacity` is the buffer
/// size in characters; `0` only asks for the length.
///
/// The source ends at the first NUL or after 32766 code units, whichever comes
/// first. Unknown or unfinished `%` sequences are copied unchanged. Capacities above
/// 32767 are clamped to 32767, as kernelbase does.
#[must_use]
pub fn expand_environment_strings_for_user(env: &[u16], src: &[u16], capacity: usize) -> Expansion {
    let mut dst = vec![0; capacity.min(UNICODE_STRING_MAX_CHARS)];
    let bounded_src = &src[..src.len().min(UNICODE_STRING_MAX_CHARS - 1)];
    let source_end = bounded_src
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(bounded_src.len());
    let (status, required) = expand_environment_strings(env, &bounded_src[..source_end], &mut dst);
    let end = dst.iter().position(|&c| c == 0).unwrap_or(dst.len());
    dst.truncate(end);
    Expansion {
        text: dst,
        required,
        complete: status == STATUS_SUCCESS,
    }
}
