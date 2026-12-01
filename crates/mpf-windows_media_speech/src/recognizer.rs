//! `recognizer.c`: successful, OS-independent session transitions.
use crate::async_info::AsyncInfo;
use crate::event_handlers::EventHandlers;
use crate::list_constraint::ListConstraint;
use crate::vector::Vector;
use crate::{HResult, COR_E_INVALIDOPERATION, E_NOTIMPL, E_POINTER, S_OK};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RecognizerState {
    #[default]
    Idle,
    Capturing,
    Processing,
    SoundStarted,
    SoundEnded,
    SpeechDetected,
    Paused,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureFormat {
    pub format_tag: u16,
    pub samples_per_second: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub average_bytes_per_second: u32,
    pub buffer_duration: u64,
}
pub const CAPTURE_FORMAT: CaptureFormat = CaptureFormat {
    format_tag: 1,
    samples_per_second: 16000,
    channels: 1,
    bits_per_sample: 16,
    block_align: 2,
    average_bytes_per_second: 32000,
    buffer_duration: 5_000_000,
};

#[derive(Default)]
pub struct Session {
    running: bool,
    paused: bool,
    state: RecognizerState,
    pub completed: EventHandlers<()>,
    pub result_generated: EventHandlers<()>,
}
impl Session {
    pub fn state(&self) -> RecognizerState {
        self.state
    }
    pub fn start_async(&mut self) -> Result<AsyncInfo<()>, HResult> {
        if self.running {
            return Err(COR_E_INVALIDOPERATION);
        }
        self.running = true;
        self.state = RecognizerState::Capturing;
        Ok(AsyncInfo::new())
    }
    pub fn stop_async(&mut self) -> Result<AsyncInfo<()>, HResult> {
        if !self.running {
            return Err(COR_E_INVALIDOPERATION);
        }
        self.running = false;
        self.paused = false;
        self.state = RecognizerState::Idle;
        Ok(AsyncInfo::new())
    }
    pub fn pause_async(&mut self) -> AsyncInfo<()> {
        if self.running {
            self.paused = true;
            self.state = RecognizerState::Paused;
        }
        AsyncInfo::new()
    }
    pub fn resume(&mut self) -> HResult {
        if self.running {
            self.paused = false;
            self.state = RecognizerState::Capturing;
        }
        S_OK
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    pub fn auto_stop_silence_timeout(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn set_auto_stop_silence_timeout(&mut self, _duration: i64) -> HResult {
        E_NOTIMPL
    }
    pub fn start_with_mode_async(&mut self, _mode: i32) -> HResult {
        E_NOTIMPL
    }
    pub fn cancel_async(&mut self) -> HResult {
        E_NOTIMPL
    }
}

pub struct Recognizer {
    pub session: Session,
    pub constraints: Vector<ListConstraint>,
}
impl Default for Recognizer {
    fn default() -> Self {
        Self::new(None)
    }
}
impl Recognizer {
    /// Wine ignores the requested language.
    pub fn new(_language: Option<&str>) -> Self {
        Self {
            session: Session::default(),
            constraints: Vector::new(),
        }
    }
    pub fn get_state(&self, output: Option<&mut RecognizerState>) -> HResult {
        let Some(output) = output else {
            return E_POINTER;
        };
        *output = self.session.state();
        S_OK
    }
    /// Complete explicitly with `finish_compilation`; no thread is created.
    pub fn compile_constraints_async(&self) -> AsyncInfo<u32> {
        AsyncInfo::new()
    }
    pub fn close(&mut self) -> HResult {
        E_NOTIMPL
    }
}
/// `compilation_result_get_Status` and `recognizer_compile_constraints_async`: Success = 0.
pub fn finish_compilation(operation: &mut AsyncInfo<u32>) {
    operation.complete(S_OK, Some(0));
}
/// Successful async action callback for Start/Stop/Pause.
pub fn finish_action(operation: &mut AsyncInfo<()>) {
    operation.complete(S_OK, None);
}
