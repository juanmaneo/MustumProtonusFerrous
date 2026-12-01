//! The DLL exports from Wine's `dlls/windows.media/main.c` and `windows.media.spec`.

use crate::captions::CaptionsStatics;
use crate::transcoder::MediaTranscoderStatics;
use crate::{Hresult, CLASS_E_CLASSNOTAVAILABLE, S_FALSE};

/// `RuntimeClass_Windows_Media_ClosedCaptioning_ClosedCaptionProperties`.
pub const RUNTIME_CLASS_CLOSED_CAPTION_PROPERTIES: &str =
    "Windows.Media.ClosedCaptioning.ClosedCaptionProperties";
/// `RuntimeClass_Windows_Media_Transcoding_MediaTranscoder`.
pub const RUNTIME_CLASS_MEDIA_TRANSCODER: &str = "Windows.Media.Transcoding.MediaTranscoder";

/// The runtime classes `DllGetActivationFactory` knows (`classes.idl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationClass {
    /// `captions_factory`.
    ClosedCaptionProperties,
    /// `media_transcoder_factory`.
    MediaTranscoder,
}

/// The DLL's two static factory objects (`captions_statics` and `media_transcoder_statics`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct WindowsMedia {
    pub captions: CaptionsStatics,
    pub transcoder: MediaTranscoderStatics,
}

/// `DllCanUnloadNow`: the spec exports it with no body in this directory, so Wine links the
/// `libs/winecrt0/dll_canunload.c` default, which always returns `S_FALSE`.
#[must_use]
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// `DllGetClassObject`: a stub that provides no class objects.
#[must_use]
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllGetActivationFactory`. `class_id` is the HSTRING's raw buffer (empty for the NULL
/// HSTRING, as `WindowsGetStringRawBuffer` returns `L""`). The comparison is `wcscmp`, so
/// the name ends at its first NUL and is case-sensitive.
///
/// On a match the C code calls `IActivationFactory_QueryInterface(factory,
/// &IID_IActivationFactory, ...)`, which always succeeds and adds one reference to that
/// static factory; this adds the same reference.
pub fn dll_get_activation_factory(
    dll: &mut WindowsMedia,
    class_id: &[u16],
) -> Result<ActivationClass, Hresult> {
    if wcscmp_eq(class_id, RUNTIME_CLASS_CLOSED_CAPTION_PROPERTIES) {
        dll.captions.add_ref();
        Ok(ActivationClass::ClosedCaptionProperties)
    } else if wcscmp_eq(class_id, RUNTIME_CLASS_MEDIA_TRANSCODER) {
        dll.transcoder.add_ref();
        Ok(ActivationClass::MediaTranscoder)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `wcscmp(buffer, expected) == 0`, where `buffer` ends at its first NUL.
fn wcscmp_eq(buffer: &[u16], expected: &str) -> bool {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    buffer[..end].iter().copied().eq(expected.encode_utf16())
}
