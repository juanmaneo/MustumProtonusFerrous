//! Bounded attribute handling from Wine 11.22 `win32u_context_create`.
//!
//! Source: dlls/win32u/opengl.c:3064-3113. This models parsing after Wine's
//! pixel-format check and stops before root-context selection and the driver call;
//! it does not predict context creation success or error precedence against those checks.

use std::fmt;

/// Attribute key for the requested major version (Wine's initial value is `-1`).
pub const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
/// Attribute key for the requested minor version (Wine's initial value is `-1`).
pub const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
/// Attribute key for context flags; Wine retains only debug and forward-compatible bits.
pub const WGL_CONTEXT_FLAGS_ARB: i32 = 0x2094;
/// Attribute key for the profile mask; zero requests Wine's version-dependent default.
pub const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
/// Attribute key for the driver's no-error request, retained as an unvalidated integer.
pub const WGL_CONTEXT_OPENGL_NO_ERROR_ARB: i32 = 0x31b3;
/// Debug bit in [`WGL_CONTEXT_FLAGS_ARB`].
pub const WGL_CONTEXT_DEBUG_BIT_ARB: i32 = 0x0001;
/// Forward-compatible bit in [`WGL_CONTEXT_FLAGS_ARB`].
pub const WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB: i32 = 0x0002;
/// Core bit in [`WGL_CONTEXT_PROFILE_MASK_ARB`].
pub const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x0001;
/// Compatibility bit in [`WGL_CONTEXT_PROFILE_MASK_ARB`].
pub const WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB: i32 = 0x0002;
/// ES profile bit, rejected locally by Wine 11.22.
pub const WGL_CONTEXT_ES2_PROFILE_BIT_EXT: i32 = 0x0004;
/// Wine's Win32 error for an ES or otherwise unsupported profile mask.
pub const ERROR_INVALID_PROFILE_ARB: u32 = 0x2096;

/// A bounded-input failure or Wine's local profile validation failure.
///
/// Bounds failures are safe-slice API errors, not claims about Wine's behavior
/// when a C caller supplies unreadable or unterminated memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ContextAttributeError {
    /// A non-null slice ended without a zero in an attribute-key position.
    MissingTerminator,
    /// A nonzero key at the zero-based word `index` had no following value.
    MissingValue {
        /// Word index of the dangling key, not a pair index.
        index: usize,
        /// The dangling key, including unknown keys that Wine otherwise ignores.
        key: i32,
    },
    /// The final profile mask contained ES or bits outside core/compatibility.
    InvalidProfile {
        /// The original signed input mask, preserving every input bit.
        mask: i32,
    },
}

impl ContextAttributeError {
    /// Returns Wine's error code for a local semantic failure.
    ///
    /// Bounds errors return `None`: Wine's pointer walk has no equivalent
    /// bounded-input error, and this API does not maintain thread last error.
    #[must_use]
    pub fn win32_error(&self) -> Option<u32> {
        match self {
            Self::InvalidProfile { .. } => Some(ERROR_INVALID_PROFILE_ARB),
            Self::MissingTerminator | Self::MissingValue { .. } => None,
        }
    }
}

impl fmt::Display for ContextAttributeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTerminator => {
                formatter.write_str("context attribute slice has no key-position zero terminator")
            }
            Self::MissingValue { index, key } => write!(
                formatter,
                "context attribute key {key:#x} at word {index} has no value"
            ),
            Self::InvalidProfile { mask } => {
                write!(formatter, "unsupported context profile mask {mask:#x}")
            }
        }
    }
}

impl std::error::Error for ContextAttributeError {}

/// Normalized request attributes immediately before Wine's root/driver handling.
///
/// These are not actual context attributes. No HDC, pixel format, share handle,
/// extension availability, host version support, or driver outcome is checked.
/// Values retain the signed `int` representation of the input list; accepted
/// flags and profiles contain only the nonnegative bits Wine retains.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContextAttributes {
    major: i32,
    minor: i32,
    flags: i32,
    profile: i32,
    no_error: i32,
}

impl ContextAttributes {
    /// Parses pairs and applies Wine 11.22's local validation/normalization.
    ///
    /// `None` models a null list. A non-null slice must contain a zero key;
    /// `Some(&[])` is not a null list. Only key positions terminate the walk,
    /// the terminator needs no value, and everything after it is ignored.
    /// The slice length is the only bound: there is no invented pair limit.
    /// Parsing is allocation-free, linear in the consumed prefix, and never
    /// reads outside the slice.
    ///
    /// Unknown keys are ignored, not rejected or forwarded as extra fields.
    /// Duplicates overwrite earlier values before validation. Version values
    /// and the raw no-error integer are not range-checked. Unknown flag bits
    /// are masked, not rejected. Both core and compatibility bits together
    /// pass local validation and remain subject to the driver.
    ///
    /// # Errors
    /// Returns [`ContextAttributeError::MissingTerminator`] at the end of a
    /// complete but unterminated pair sequence (including an empty slice), or
    /// [`ContextAttributeError::MissingValue`] for a final nonzero key without
    /// a value. Bounds errors precede semantic validation. After termination,
    /// returns [`ContextAttributeError::InvalidProfile`] for ES/unknown profile
    /// bits, even if legacy-version normalization would replace the profile.
    pub fn parse(attributes: Option<&[i32]>) -> Result<Self, ContextAttributeError> {
        let attribute_list = match attributes {
            Some(words) => words,
            None => &[0],
        };
        let mut remaining = attribute_list;
        let mut parsed = Self {
            major: -1,
            minor: -1,
            flags: 0,
            profile: 0,
            no_error: 0,
        };

        loop {
            let Some((&key, value_words)) = remaining.split_first() else {
                return Err(ContextAttributeError::MissingTerminator);
            };
            if key == 0 {
                break;
            }
            let (&value, next_pair) =
                value_words
                    .split_first()
                    .ok_or(ContextAttributeError::MissingValue {
                        index: attribute_list.len() - remaining.len(),
                        key,
                    })?;
            match key {
                WGL_CONTEXT_MAJOR_VERSION_ARB => parsed.major = value,
                WGL_CONTEXT_MINOR_VERSION_ARB => parsed.minor = value,
                WGL_CONTEXT_FLAGS_ARB => parsed.flags = value,
                WGL_CONTEXT_PROFILE_MASK_ARB => parsed.profile = value,
                WGL_CONTEXT_OPENGL_NO_ERROR_ARB => parsed.no_error = value,
                _ => {}
            }
            remaining = next_pair;
        }

        // Signed bit tests preserve C's int-to-GLuint bit patterns without casts.
        let supported_profiles =
            WGL_CONTEXT_CORE_PROFILE_BIT_ARB | WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB;
        if parsed.profile & !supported_profiles != 0 {
            return Err(ContextAttributeError::InvalidProfile {
                mask: parsed.profile,
            });
        }
        parsed.flags &= WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB | WGL_CONTEXT_DEBUG_BIT_ARB;

        if (0..3).contains(&parsed.major)
            || (parsed.major == 3
                && parsed.minor <= 1
                && parsed.flags & WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB == 0)
        {
            parsed.profile = WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB;
            parsed.major = -1;
            parsed.minor = -1;
            parsed.flags &= !WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB;
        } else if (parsed.major > 3 || parsed.minor >= 2) && parsed.profile == 0 {
            parsed.profile = WGL_CONTEXT_CORE_PROFILE_BIT_ARB;
        } else if parsed.profile == 0 {
            parsed.profile = WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB;
        }

        Ok(parsed)
    }

    /// Returns the normalized `(major, minor)` request; `-1` is Wine's unset sentinel.
    ///
    /// No version support is implied. Other negative values and arbitrarily high
    /// values survive wherever Wine does not replace a legacy request.
    #[must_use]
    pub fn version(&self) -> (i32, i32) {
        (self.major, self.minor)
    }

    /// Returns retained WGL debug/forward-compatible request bits, not GL query flags.
    #[must_use]
    pub fn flags(&self) -> i32 {
        self.flags
    }

    /// Returns the normalized profile request; both supported bits may coexist.
    #[must_use]
    pub fn profile_mask(&self) -> i32 {
        self.profile
    }

    /// Returns the raw no-error integer for driver handling, without boolean coercion.
    #[must_use]
    pub fn no_error(&self) -> i32 {
        self.no_error
    }
}
