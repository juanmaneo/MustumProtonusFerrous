//! `Windows.Media.Transcoding.MediaTranscoder` from Wine's `dlls/windows.media/transcoder.c`:
//! the static activation factory (`struct media_transcoder_statics`) and the instances it
//! creates (`struct media_transcoder`).

use crate::com::{
    decrement, increment, is_factory_interface, IID_IAGILEOBJECT, IID_IINSPECTABLE,
    IID_IMEDIATRANSCODER, IID_IUNKNOWN,
};
use crate::{Guid, Hresult, Interface, E_NOINTERFACE, E_NOTIMPL};

/// `Windows.Foundation.TimeSpan`: a duration in 100-nanosecond units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeSpan {
    pub duration: i64,
}

/// `struct media_transcoder_statics`. The static object starts with one reference.
#[derive(Debug, PartialEq, Eq)]
pub struct MediaTranscoderStatics {
    pub(crate) ref_count: i32,
}

impl Default for MediaTranscoderStatics {
    fn default() -> Self {
        Self { ref_count: 1 }
    }
}

impl MediaTranscoderStatics {
    /// The current reference count (`impl->ref`).
    #[must_use]
    pub fn ref_count(&self) -> i32 {
        self.ref_count
    }

    /// `factory_QueryInterface`: only `IUnknown`, `IInspectable` and `IActivationFactory`.
    /// `IAgileObject` and `IMediaTranscoder` give `E_NOINTERFACE`. Success adds a reference.
    pub fn query_interface(&mut self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_factory_interface(iid) {
            self.add_ref();
            Ok(Interface::ActivationFactory)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// `factory_AddRef`. Returns the new count.
    pub fn add_ref(&mut self) -> u32 {
        increment(&mut self.ref_count)
    }

    /// `factory_Release`. Returns the new count. The object is static, so nothing is freed.
    pub fn release(&mut self) -> u32 {
        decrement(&mut self.ref_count)
    }

    /// `factory_GetIids`: a stub.
    #[must_use]
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName`: a stub.
    #[must_use]
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel`: a stub.
    #[must_use]
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a new transcoder with one reference. The factory's own
    /// count is not touched.
    pub fn activate_instance(&self) -> Result<MediaTranscoder, Hresult> {
        Ok(MediaTranscoder { ref_count: 1 })
    }
}

/// `struct media_transcoder`. It keeps no property state: every accessor is a stub.
#[derive(Debug, PartialEq, Eq)]
pub struct MediaTranscoder {
    pub(crate) ref_count: i32,
}

impl MediaTranscoder {
    /// The current reference count (`impl->ref`).
    #[must_use]
    pub fn ref_count(&self) -> i32 {
        self.ref_count
    }

    /// `media_transcoder_QueryInterface`: `IUnknown`, `IInspectable`, `IAgileObject` and
    /// `IMediaTranscoder`. `IActivationFactory` is not listed. Success adds a reference.
    pub fn query_interface(&mut self, iid: &Guid) -> Result<Interface, Hresult> {
        if *iid == IID_IUNKNOWN
            || *iid == IID_IINSPECTABLE
            || *iid == IID_IAGILEOBJECT
            || *iid == IID_IMEDIATRANSCODER
        {
            self.add_ref();
            Ok(Interface::MediaTranscoder)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// `media_transcoder_AddRef`. Returns the new count.
    pub fn add_ref(&mut self) -> u32 {
        increment(&mut self.ref_count)
    }

    /// `media_transcoder_Release`. Returns the new count. At 0 the C code frees the object;
    /// here the owner does that by dropping it.
    pub fn release(&mut self) -> u32 {
        decrement(&mut self.ref_count)
    }

    /// `media_transcoder_GetIids`: a stub.
    #[must_use]
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_GetRuntimeClassName`: a stub.
    #[must_use]
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_GetTrustLevel`: a stub.
    #[must_use]
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_put_TrimStartTime`: a stub; the value is not stored.
    #[must_use]
    pub fn put_trim_start_time(&mut self, _value: TimeSpan) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_get_TrimStartTime`: a stub that writes no value.
    pub fn trim_start_time(&self) -> Result<TimeSpan, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `media_transcoder_put_TrimStopTime`: a stub; the value is not stored.
    #[must_use]
    pub fn put_trim_stop_time(&mut self, _value: TimeSpan) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_get_TrimStopTime`: a stub that writes no value.
    pub fn trim_stop_time(&self) -> Result<TimeSpan, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `media_transcoder_put_AlwaysReencode`: a stub; the value is not stored.
    #[must_use]
    pub fn put_always_reencode(&mut self, _value: bool) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_get_AlwaysReencode`: a stub that writes no value.
    pub fn always_reencode(&self) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `media_transcoder_put_HardwareAccelerationEnabled`: a stub; the value is not stored.
    #[must_use]
    pub fn put_hardware_acceleration_enabled(&mut self, _value: bool) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_get_HardwareAccelerationEnabled`: a stub that writes no value.
    pub fn hardware_acceleration_enabled(&self) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `media_transcoder_AddAudioEffect`: a stub. `activatable_class_id` is the HSTRING's
    /// UTF-16 buffer.
    #[must_use]
    pub fn add_audio_effect(&mut self, _activatable_class_id: &[u16]) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_AddAudioEffectWithSettings`: a stub. The `IPropertySet`
    /// configuration is not modeled.
    #[must_use]
    pub fn add_audio_effect_with_settings(
        &mut self,
        _activatable_class_id: &[u16],
        _effect_required: bool,
    ) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_AddVideoEffect`: a stub.
    #[must_use]
    pub fn add_video_effect(&mut self, _activatable_class_id: &[u16]) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_AddVideoEffectWithSettings`: a stub. The `IPropertySet`
    /// configuration is not modeled.
    #[must_use]
    pub fn add_video_effect_with_settings(
        &mut self,
        _activatable_class_id: &[u16],
        _effect_required: bool,
    ) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_ClearEffects`: a stub.
    #[must_use]
    pub fn clear_effects(&mut self) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_PrepareFileTranscodeAsync`: a stub. The storage files, encoding
    /// profile and async operation are not modeled.
    #[must_use]
    pub fn prepare_file_transcode_async(&mut self) -> Hresult {
        E_NOTIMPL
    }

    /// `media_transcoder_PrepareStreamTranscodeAsync`: a stub. The streams, encoding profile
    /// and async operation are not modeled.
    #[must_use]
    pub fn prepare_stream_transcode_async(&mut self) -> Hresult {
        E_NOTIMPL
    }
}
