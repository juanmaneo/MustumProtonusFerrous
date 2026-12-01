//! Portable state and value behavior of Wine `dlls/windows.media.speech`.
//!
//! Ported: class-name activation lookup, generic HSTRING-vector semantics, list constraints,
//! event tokens and ordering, recognizer session transitions, async status/handlers, synthesizer
//! options, voice values and lookup, and the empty synthesis stream. See the modules below.
//!
//! Skipped: COM vtables, reference counting, WinRT/HSTRING allocation, worker threads, audio
//! capture and playback, locale OS calls, and stub-only COM methods. The caller supplies the
//! locale and its localized display name when constructing voices.
//!
//! Reference quirks retained: an async completion after Close preserves Closed but records the
//! result; assigning a NULL completion handler still counts as the one allowed assignment;
//! generic vector GetMany at the end returns E_BOUNDS, voice GetMany returns an empty list;
//! unknown event tokens are removed successfully; Cancel after Close returns
//! E_ILLEGAL_METHOD_CALL (a Wine `todo_wine` difference from Windows).
//!
//! Divergences: NULL pointer checks use Option where useful; InsertAt beyond the end returns
//! E_BOUNDS rather than invoking C undefined behavior. Rust value cloning replaces COM ownership;
//! vector IndexOf uses shared Arc identity to model HSTRING/COM pointer identity, not text equality.
//! Out-of-memory HRESULT paths are not reproduced. Strings use UTF-8 rather than arbitrary UTF-16.
//! Session worker/thread bookkeeping is folded into a running flag, assuming successful OS setup.
//! Async operations finish explicitly via `complete`/`finish` or the component's `finish_*` helpers;
//! no timing, thread races, or actual speech processing is simulated. Callbacks run synchronously;
//! event-list mutation during notification is not supported. Voice caches are explicitly owned
//! instead of process-global. Stub methods without meaningful portable state are omitted.

pub mod activation;
pub mod async_info;
pub mod event_handlers;
pub mod list_constraint;
pub mod recognizer;
pub mod synthesizer;
pub mod vector;

pub type HResult = u32;
pub const S_OK: HResult = 0;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_POINTER: HResult = 0x8000_4003;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const E_BOUNDS: HResult = 0x8000_000b;
pub const E_ILLEGAL_METHOD_CALL: HResult = 0x8000_000e;
pub const E_ILLEGAL_STATE_CHANGE: HResult = 0x8000_000d;
pub const E_ILLEGAL_DELEGATE_ASSIGNMENT: HResult = 0x8000_0018;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;
pub const COR_E_INVALIDOPERATION: HResult = 0x8013_1509;
pub const STATUS_PENDING: HResult = 0x103;

#[cfg(test)]
mod edge_checks;
pub const MODULE: &str = "windows.media.speech.dll";
pub const IMPORTS: &str = "combase uuid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 9;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.media.speech.dll");
        assert_eq!(IMPORTS, "combase uuid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 9)
        );
    }
}
