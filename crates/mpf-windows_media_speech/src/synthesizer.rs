//! `synthesizer.c`: dummy voices, unvalidated options and empty streams.
use crate::async_info::{AsyncInfo, AsyncStatus};
use crate::vector::{Vector, View};
use crate::{HResult, E_BOUNDS, E_NOTIMPL, E_POINTER, S_OK};
use std::sync::Arc;

/// Public fields are the reference's plain get/put properties. Silence values deliberately
/// remain integers: Wine accepts values outside the enum, as well as any floating-point value.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub include_word_boundary: bool,
    pub include_sentence_boundary: bool,
    pub audio_volume: f64,
    pub speaking_rate: f64,
    pub audio_pitch: f64,
    pub appended_silence: i32,
    pub punctuation_silence: i32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            include_word_boundary: false,
            include_sentence_boundary: false,
            audio_volume: 1.0,
            speaking_rate: 1.0,
            audio_pitch: 1.0,
            appended_silence: 0,
            punctuation_silence: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VoiceGender {
    Male,
    Female,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub display_name: String,
    pub language: String,
    pub description: String,
    pub gender: VoiceGender,
}
impl Voice {
    pub fn new(
        display_name: &str,
        id: &str,
        locale: &str,
        localized_name: &str,
        gender: VoiceGender,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            language: locale.into(),
            description: format!("{display_name} - {localized_name}"),
            gender,
        }
    }
}
/// Explicitly owned replacement for the global voice cache's lifetime.
pub struct Voices {
    voice: Arc<Voice>,
}
impl Voices {
    pub fn new(locale: &str, localized_name: &str) -> Self {
        Self {
            voice: Arc::new(Voice::new(
                "Dummy voice",
                "--void--",
                locale,
                localized_name,
                VoiceGender::Male,
            )),
        }
    }
    pub fn size(&self) -> usize {
        1
    }
    pub fn get_at(&self, index: usize) -> Result<Arc<Voice>, HResult> {
        if index == 0 {
            Ok(self.voice.clone())
        } else {
            Err(E_BOUNDS)
        }
    }
    pub fn get_many(&self, start: usize, count: usize) -> Vec<Arc<Voice>> {
        if start == 0 && count != 0 {
            vec![self.voice.clone()]
        } else {
            Vec::new()
        }
    }
    /// On failure the reference leaves `index` untouched.
    pub fn index_of(&self, voice: &Arc<Voice>, index: &mut usize) -> bool {
        if Arc::ptr_eq(voice, &self.voice) {
            *index = 0;
            true
        } else {
            false
        }
    }
    pub fn default_voice(&self) -> Arc<Voice> {
        Arc::new((*self.voice).clone())
    }
}

pub struct Synthesizer {
    pub options: Options,
    voice: Arc<Voice>,
    voices: Voices,
}
impl Synthesizer {
    pub fn new(locale: &str, localized_name: &str) -> Self {
        let voices = Voices::new(locale, localized_name);
        Self {
            options: Options::default(),
            voice: voices.default_voice(),
            voices,
        }
    }
    pub fn voice(&self) -> Arc<Voice> {
        self.voice.clone()
    }
    pub fn set_voice(&mut self, voice: Arc<Voice>) -> HResult {
        if voice.id != self.voices.voice.id {
            return E_BOUNDS;
        }
        self.voice = voice;
        S_OK
    }
    /// Both text and SSML are ignored by Wine, even NULL/invalid SSML.
    pub fn synthesize_text(&self, _text: Option<&str>) -> AsyncInfo<SynthesisStream> {
        AsyncInfo::new()
    }
    pub fn synthesize_ssml(&self, _ssml: Option<&str>) -> AsyncInfo<SynthesisStream> {
        AsyncInfo::new()
    }
    pub fn close(&mut self) -> HResult {
        E_NOTIMPL
    }
}
pub fn finish_synthesis(operation: &mut AsyncInfo<SynthesisStream>) {
    operation.complete(S_OK, Some(SynthesisStream));
}

#[derive(Debug, PartialEq, Eq)]
pub struct SynthesisStream;
impl SynthesisStream {
    pub fn size(&self) -> u64 {
        0
    }
    pub fn position(&self) -> (HResult, u64) {
        (E_NOTIMPL, 0)
    }
    pub fn can_read(&self) -> (HResult, bool) {
        (E_NOTIMPL, false)
    }
    pub fn can_write(&self) -> (HResult, bool) {
        (E_NOTIMPL, false)
    }
    pub fn set_size(&self, _size: u64) -> HResult {
        E_NOTIMPL
    }
    pub fn seek(&self, _position: u64) -> HResult {
        E_NOTIMPL
    }
    pub fn input_stream_at(&self, _position: u64) -> HResult {
        E_NOTIMPL
    }
    pub fn output_stream_at(&self, _position: u64) -> HResult {
        E_NOTIMPL
    }
    pub fn clone_stream(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn markers(&self) -> View<()> {
        Vector::new().get_view()
    }
    /// Count/options have no effect. The supplied buffer is returned unchanged by identity.
    pub fn read_async<T>(
        &self,
        buffer: Option<Arc<T>>,
        _count: u32,
        _options: u32,
    ) -> Result<ReadOperation<T>, HResult> {
        Ok(ReadOperation {
            buffer: buffer.ok_or(E_POINTER)?,
        })
    }
}
pub struct ReadOperation<T> {
    buffer: Arc<T>,
}
impl<T> ReadOperation<T> {
    pub fn result(&self) -> Arc<T> {
        self.buffer.clone()
    }
    pub fn id(&self) -> u32 {
        1
    }
    pub fn status(&self) -> AsyncStatus {
        AsyncStatus::Completed
    }
    pub fn error_code(&self) -> HResult {
        S_OK
    }
    pub fn cancel(&self) -> HResult {
        S_OK
    }
    pub fn close(&self) -> HResult {
        S_OK
    }
    pub fn put_progress(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_progress(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn put_completed(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_completed(&self) -> HResult {
        E_NOTIMPL
    }
}
