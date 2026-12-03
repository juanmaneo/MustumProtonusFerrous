use std::fmt;

/// Errors reported by the safe atlthunk model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlThunkError {
    /// The thunk encoding size is zero or larger than one 4096-byte page.
    InvalidCodeSize(usize),
    /// The handle was not issued by this allocator, or its slot was already released.
    InvalidHandle,
    /// The pool has no unclaimed slot left.
    PoolExhausted,
    /// The build targets an architecture without thunk support.
    UnsupportedArchitecture,
}

impl fmt::Display for AtlThunkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCodeSize(size) => {
                write!(
                    f,
                    "thunk code size {size} is zero or larger than one 4096-byte page"
                )
            }
            Self::InvalidHandle => write!(f, "thunk handle is not active in this allocator"),
            Self::PoolExhausted => write!(f, "thunk pool has no free slot"),
            Self::UnsupportedArchitecture => {
                write!(f, "thunk allocation is not supported on this architecture")
            }
        }
    }
}

impl std::error::Error for AtlThunkError {}
