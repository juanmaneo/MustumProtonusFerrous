//! Port of the portable logic in Wine's `dlls/windows.media/` (`main.c`, `captions.c`,
//! `transcoder.c`), checked against `dlls/windows.media/tests/media.c`.
//!
//! Ported:
//! - `DllGetActivationFactory` class-name dispatch with `wcscmp` semantics (the name ends at
//!   its first NUL; the NULL HSTRING is the empty string), including the reference the
//!   `IActivationFactory_QueryInterface` call adds to the matched static factory:
//!   [`dll_get_activation_factory`], [`ActivationClass`], [`WindowsMedia`].
//! - `DllGetClassObject`, which always returns `CLASS_E_CLASSNOTAVAILABLE`:
//!   [`dll_get_class_object`].
//! - `DllCanUnloadNow` (no body here, so `libs/winecrt0/dll_canunload.c`, always `S_FALSE`):
//!   [`dll_can_unload_now`].
//! - `ClosedCaptionProperties` (`captions.c`): the shared factory/statics object, its
//!   `QueryInterface` table and reference count, the semi-stub property getters that return
//!   the `*_Default` enum values, and the `E_NOTIMPL` stubs (`Computed*Color`, `GetIids`,
//!   `GetRuntimeClassName`, `GetTrustLevel`, `ActivateInstance`): [`CaptionsStatics`] and
//!   the IDL enums [`ClosedCaptionColor`], [`ClosedCaptionEdgeEffect`],
//!   [`ClosedCaptionOpacity`], [`ClosedCaptionSize`], [`ClosedCaptionStyle`], [`Color`].
//! - `MediaTranscoder` (`transcoder.c`): the static factory with its `QueryInterface` table
//!   and `ActivateInstance` (a new instance with one reference), and the instance's
//!   `QueryInterface` table (it answers `IAgileObject`; the factories do not), reference
//!   count and `E_NOTIMPL` stubs: [`MediaTranscoderStatics`], [`MediaTranscoder`],
//!   [`TimeSpan`].
//! - `FAILED`: [`failed`].
//!
//! Skipped:
//! - COM plumbing: vtables, `CONTAINING_RECORD`, interface pointers, and the actual freeing
//!   in `media_transcoder_Release` (the owner drops the value instead).
//! - The `calloc` failure in `factory_ActivateInstance` (`E_OUTOFMEMORY`): allocation
//!   failure cannot be induced from safe Rust.
//! - HSTRING, `IPropertySet`, `IStorageFile`, `IRandomAccessStream`, `IMediaEncodingProfile`
//!   and async-operation arguments of the stubs; they are ignored by the reference.
//! - `classes.idl` registration and the `RoGetActivationFactory`/`RoActivateInstance` side,
//!   which belongs to combase.
//!
//! Divergences from C:
//! - `QueryInterface` returns an [`Interface`] tag instead of writing `*out`; the C failure
//!   path's `*out = NULL` and `DllGetActivationFactory`'s `*factory = NULL` have no
//!   counterpart. Getters return `Result` instead of writing an out pointer; the stubs that
//!   return `E_NOTIMPL` leave their out value untouched in C, which `Err` models.
//! - NULL out pointers are not representable, so there is no NULL-argument behavior.
//! - Windows returns `E_INVALIDARG` from the `Computed*Color` getters (`media.c`, marked
//!   `todo_wine`); this port follows Wine's `E_NOTIMPL`.

mod captions;
mod com;
mod dll;
mod transcoder;

pub use captions::{
    CaptionsStatics, ClosedCaptionColor, ClosedCaptionEdgeEffect, ClosedCaptionOpacity,
    ClosedCaptionSize, ClosedCaptionStyle, Color,
};
pub use com::{
    failed, Guid, Hresult, Interface, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_NOTIMPL,
    IID_IACTIVATIONFACTORY, IID_IAGILEOBJECT, IID_ICLOSEDCAPTIONPROPERTIESSTATICS,
    IID_IINSPECTABLE, IID_IMEDIATRANSCODER, IID_IUNKNOWN, S_FALSE, S_OK,
};
pub use dll::{
    dll_can_unload_now, dll_get_activation_factory, dll_get_class_object, ActivationClass,
    WindowsMedia, RUNTIME_CLASS_CLOSED_CAPTION_PROPERTIES, RUNTIME_CLASS_MEDIA_TRANSCODER,
};
pub use transcoder::{MediaTranscoder, MediaTranscoderStatics, TimeSpan};

pub const MODULE: &str = "windows.media.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;

#[cfg(test)]
mod media_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.media.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 4)
        );
    }
}
