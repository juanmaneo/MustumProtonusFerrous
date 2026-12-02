//! Audio stream state and sample queues from Wine's `audiostream.c`.
//!
//! This is a single-threaded model: pending synchronous updates return `MS_S_PENDING` instead
//! of waiting. Input bytes are copied, rather than retaining an aliased COM sample. Filter
//! notifications, allocators, and current-clock queries are not modeled. Event/APC presence is
//! represented only to reproduce Wine's rejection of those parameters.

use std::collections::VecDeque;
use std::num::NonZeroU32;

use crate::audio::{check_receive_media_type, MediaType, WAVEFORMATEX_SIZE, WAVE_FORMAT_PCM};
use crate::audio_data::{AudioData, WaveFormat};
use crate::{
    Guid, Hresult, E_FAIL, E_INVALIDARG, E_NOTIMPL, E_OUTOFMEMORY, E_POINTER, FORMAT_WAVEFORMATEX,
    MEDIATYPE_AUDIO, MS_E_BUSY, MS_E_NOSTREAM, MS_E_NOTRUNNING, MS_S_ENDOFSTREAM, MS_S_PENDING,
    S_FALSE, S_OK, VFW_E_ALREADY_CONNECTED, VFW_E_INVALID_DIRECTION, VFW_E_WRONG_STATE,
};

pub const SSUPDATE_ASYNC: u32 = 1;
pub const SINK_ID: &str = "I{A35FF56B-9FDA-11D0-8FDF-00C04FD9189D}";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FilterState {
    #[default]
    Stopped,
    Paused,
    Running,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum StreamType {
    #[default]
    Read,
    Write,
    Transform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinDirection {
    Input,
    Output,
}

/// A handle scoped to its creating stream; it must not be used with a different stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleId(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleError {
    InvalidSample,
    OutOfMemory,
    Busy,
}

impl SampleError {
    pub const fn hresult(self) -> Hresult {
        match self {
            Self::InvalidSample => E_INVALIDARG,
            Self::OutOfMemory => E_OUTOFMEMORY,
            Self::Busy => MS_E_BUSY,
        }
    }
}

#[derive(Debug)]
struct QueuedReceive {
    data: Vec<u8>,
    position: u32,
    start_time: i64,
}

#[derive(Debug)]
struct AudioSample<'a> {
    audio_data: AudioData<'a>,
    start_time: i64,
    end_time: i64,
    length: u32,
    position: u32,
    update_hr: Hresult,
}

impl AudioSample<'_> {
    fn process_receive(&mut self, receive: &mut QueuedReceive, avg: NonZeroU32) -> Hresult {
        let info = match self.audio_data.get_info() {
            Ok(info) => info,
            Err(hr) => return hr,
        };
        let advance =
            (receive.data.len() as u32 - receive.position).min(self.length - self.position);
        let (src, dst) = (receive.position as usize, self.position as usize);
        let n = advance as usize;
        let (Some(src), Some(dst)) = (
            receive.data.get(src..src + n),
            info.data.get_mut(dst..dst + n),
        ) else {
            return E_INVALIDARG;
        };
        dst.copy_from_slice(src);
        if self.position == 0 {
            self.start_time = stream_time_from_position(receive.start_time, receive.position, avg);
        }
        receive.position += advance;
        self.position += advance;
        self.end_time = stream_time_from_position(receive.start_time, receive.position, avg);
        if self.position == self.length {
            S_OK
        } else {
            MS_S_PENDING
        }
    }
}

/// The single, fixed AM_MEDIA_TYPE offered by Wine's audio pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumeratedMediaType {
    pub media_type: MediaType,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub format: WaveFormat,
}

#[derive(Debug, Default, Clone)]
pub struct EnumMediaTypes {
    index: u32,
}

impl EnumMediaTypes {
    /// At most one type is returned, even when `count` is larger than one.
    pub fn next_types(&mut self, count: u32) -> (Hresult, Option<EnumeratedMediaType>) {
        if count != 0 && self.index == 0 {
            self.index = 1;
            let media_type = EnumeratedMediaType {
                media_type: MediaType {
                    majortype: MEDIATYPE_AUDIO,
                    formattype: FORMAT_WAVEFORMATEX,
                    cb_format: WAVEFORMATEX_SIZE,
                    format_tag: WAVE_FORMAT_PCM,
                },
                subtype: Guid::default(),
                fixed_size_samples: true,
                temporal_compression: false,
                sample_size: 2,
                format: WaveFormat::default(),
            };
            (if count == 1 { S_OK } else { S_FALSE }, Some(media_type))
        } else {
            (if count == 0 { S_OK } else { S_FALSE }, None)
        }
    }

    pub fn skip(&mut self, count: u32) -> Hresult {
        self.index = self.index.wrapping_add(count);
        S_OK
    }

    pub fn reset(&mut self) -> Hresult {
        self.index = 0;
        S_OK
    }
}

/// Format, pin, and sample state. Samples and their audio buffers live until the stream is dropped.
#[derive(Debug, Default)]
pub struct AudioMediaStream<'a> {
    requested_format: Option<WaveFormat>,
    connected_format: Option<WaveFormat>,
    purpose_id: Guid,
    stream_type: StreamType,
    state: FilterState,
    eos: bool,
    flushing: bool,
    segment_start: i64,
    receive_queue: VecDeque<QueuedReceive>,
    update_queue: VecDeque<usize>,
    samples: Vec<AudioSample<'a>>,
}

impl<'a> AudioMediaStream<'a> {
    /// Stores a PCM format unless it conflicts with a requested or connected format.
    pub fn set_format(&mut self, format: Option<&WaveFormat>) -> Hresult {
        let Some(format) = format else {
            return E_POINTER;
        };
        if format.format_tag != WAVE_FORMAT_PCM {
            return E_INVALIDARG;
        }
        if self
            .connected_format
            .is_some_and(|connected| connected != *format)
            || self
                .requested_format
                .is_some_and(|requested| requested != *format)
        {
            return E_INVALIDARG;
        }

        self.requested_format = Some(*format);
        S_OK
    }

    /// Attaches an already-negotiated PCM connection from an output pin.
    pub fn connect(&mut self, format: &WaveFormat) -> Hresult {
        let mt = MediaType {
            majortype: MEDIATYPE_AUDIO,
            formattype: FORMAT_WAVEFORMATEX,
            cb_format: WAVEFORMATEX_SIZE,
            format_tag: format.format_tag,
        };
        self.receive_connection(&mt, format, PinDirection::Output)
    }

    /// The format represents `mt.pbFormat`. Its tag must agree with `mt.format_tag`.
    pub fn receive_connection(
        &mut self,
        mt: &MediaType,
        format: &WaveFormat,
        peer: PinDirection,
    ) -> Hresult {
        let hr = check_receive_media_type(mt);
        if hr != S_OK {
            return hr;
        }
        if mt.format_tag != format.format_tag {
            return E_INVALIDARG;
        }
        if self.connected_format.is_some() {
            return VFW_E_ALREADY_CONNECTED;
        }
        if peer != PinDirection::Output {
            return VFW_E_INVALID_DIRECTION;
        }
        if self
            .requested_format
            .is_some_and(|requested| requested != *format)
        {
            return E_INVALIDARG;
        }

        self.connected_format = Some(*format);
        S_OK
    }

    /// Removes the current connection, preserving the format requested with `set_format`.
    pub fn disconnect(&mut self) -> Hresult {
        if self.connected_format.take().is_none() {
            return S_FALSE;
        }
        S_OK
    }

    /// Copies the connected format to the caller, or reports that no stream is connected.
    pub fn get_format(&self, output: Option<&mut WaveFormat>) -> Hresult {
        let Some(output) = output else {
            return E_POINTER;
        };
        let Some(format) = self.connected_format else {
            return MS_E_NOSTREAM;
        };

        *output = format;
        S_OK
    }

    pub fn initialize(&mut self, purpose_id: Guid, stream_type: StreamType) -> Hresult {
        self.purpose_id = purpose_id;
        self.stream_type = stream_type;
        S_OK
    }

    pub fn get_information(&self) -> (Guid, StreamType) {
        (self.purpose_id, self.stream_type)
    }

    pub fn set_state(&mut self, state: FilterState) -> Hresult {
        if state == FilterState::Stopped {
            self.receive_queue.clear();
        }
        if self.state == FilterState::Stopped {
            self.eos = false;
        }
        self.state = state;
        S_OK
    }

    pub fn query_direction(&self) -> PinDirection {
        PinDirection::Input
    }

    pub fn query_id(&self) -> &'static str {
        SINK_ID
    }

    pub fn enum_media_types(&self) -> EnumMediaTypes {
        EnumMediaTypes::default()
    }

    pub fn create_sample(&mut self, audio_data: AudioData<'a>) -> Result<SampleId, SampleError> {
        self.samples
            .try_reserve(1)
            .map_err(|_| SampleError::OutOfMemory)?;
        self.samples.push(AudioSample {
            audio_data,
            start_time: 0,
            end_time: 0,
            length: 0,
            position: 0,
            update_hr: S_OK,
        });
        Ok(SampleId(self.samples.len() - 1))
    }

    fn sample(&self, id: SampleId) -> Result<&AudioSample<'a>, SampleError> {
        self.samples.get(id.0).ok_or(SampleError::InvalidSample)
    }

    pub fn sample_times(&self, id: SampleId) -> Result<(i64, i64), SampleError> {
        let sample = self.sample(id)?;
        Ok((sample.start_time, sample.end_time))
    }

    pub fn completion_status(&self, id: SampleId, flags: u32) -> Hresult {
        let Ok(sample) = self.sample(id) else {
            return E_INVALIDARG;
        };
        if flags != 0 {
            return E_NOTIMPL;
        }
        sample.update_hr
    }

    pub fn sample_audio_data(&self, id: SampleId) -> Result<&AudioData<'a>, SampleError> {
        Ok(&self.sample(id)?.audio_data)
    }

    /// Unlike Wine, mutable access is refused while a receive could still write the buffer.
    pub fn sample_audio_data_mut(
        &mut self,
        id: SampleId,
    ) -> Result<&mut AudioData<'a>, SampleError> {
        let sample = self
            .samples
            .get_mut(id.0)
            .ok_or(SampleError::InvalidSample)?;
        if sample.update_hr == MS_S_PENDING {
            return Err(SampleError::Busy);
        }
        Ok(&mut sample.audio_data)
    }

    /// Synchronous pending updates return `MS_S_PENDING`; the caller must poll instead of waiting.
    pub fn update_sample(&mut self, id: SampleId, flags: u32) -> Hresult {
        self.update_sample_with_completion(id, flags, false, false)
    }

    /// Models event/APC pointer presence, not callbacks: Wine rejects both mechanisms.
    pub fn update_sample_with_completion(
        &mut self,
        id: SampleId,
        flags: u32,
        event: bool,
        apc: bool,
    ) -> Hresult {
        let Some(sample) = self.samples.get_mut(id.0) else {
            return E_INVALIDARG;
        };
        let length = match sample.audio_data.get_info() {
            Ok(info) => info.length,
            Err(hr) => return hr,
        };
        if event && apc {
            return E_INVALIDARG;
        }
        if event || apc {
            return E_NOTIMPL;
        }
        if flags & !SSUPDATE_ASYNC != 0 {
            return E_NOTIMPL;
        }
        if self.state != FilterState::Running {
            return MS_E_NOTRUNNING;
        }
        if self.connected_format.is_none() {
            return MS_S_ENDOFSTREAM;
        }
        if sample.update_hr == MS_S_PENDING {
            return MS_E_BUSY;
        }
        if self.update_queue.try_reserve(1).is_err() {
            return E_OUTOFMEMORY;
        }
        sample.length = length;
        sample.position = 0;
        sample.update_hr = MS_S_PENDING;
        self.update_queue.push_back(id.0);
        self.process_updates();
        self.samples
            .get(id.0)
            .map_or(E_INVALIDARG, |sample| sample.update_hr)
    }

    /// `sample_time` is `None` when the sample carries no timestamp. The bytes are copied.
    pub fn receive(&mut self, data: &[u8], sample_time: Option<i64>) -> Hresult {
        if self.state == FilterState::Stopped {
            return VFW_E_WRONG_STATE;
        }
        if self.flushing {
            return S_FALSE;
        }
        if u32::try_from(data.len()).is_err() {
            return E_INVALIDARG;
        }
        let mut copy = Vec::new();
        if copy.try_reserve_exact(data.len()).is_err() || self.receive_queue.try_reserve(1).is_err()
        {
            return E_OUTOFMEMORY;
        }
        copy.extend_from_slice(data);
        self.receive_queue.push_back(QueuedReceive {
            data: copy,
            position: 0,
            start_time: sample_time.unwrap_or(0).wrapping_add(self.segment_start),
        });
        self.process_updates();
        S_OK
    }

    pub fn end_of_stream(&mut self) -> Hresult {
        if self.eos || self.flushing {
            return E_FAIL;
        }
        self.eos = true;
        self.process_updates();
        S_OK
    }

    /// Returns whether an end-of-stream was cancelled, which Wine forwards to the filter.
    pub fn begin_flush(&mut self) -> bool {
        let cancel_eos = self.eos;
        self.flushing = true;
        self.eos = false;
        self.receive_queue.clear();
        cancel_eos
    }

    pub fn end_flush(&mut self) -> Hresult {
        self.flushing = false;
        S_OK
    }

    pub fn new_segment(&mut self, start: i64) -> Hresult {
        self.segment_start = start;
        S_OK
    }

    fn finish_update(&mut self, index: usize) {
        self.update_queue.pop_front();
        if let Some(sample) = self.samples.get_mut(index) {
            let hr = sample.audio_data.set_actual(sample.position);
            if hr & 0x8000_0000 != 0 {
                sample.update_hr = hr;
            }
        }
    }

    fn process_updates(&mut self) {
        let avg = self
            .connected_format
            .and_then(|format| NonZeroU32::new(format.avg_bytes_per_sec));
        while let (Some(&index), Some(receive), Some(avg)) = (
            self.update_queue.front(),
            self.receive_queue.front_mut(),
            avg,
        ) {
            let Some(sample) = self.samples.get_mut(index) else {
                self.update_queue.pop_front();
                continue;
            };
            let update_hr = sample.process_receive(receive, avg);
            sample.update_hr = update_hr;
            let receive_done = receive.position as usize == receive.data.len();
            if update_hr != MS_S_PENDING {
                self.finish_update(index);
            }
            if receive_done {
                self.receive_queue.pop_front();
            }
        }
        if self.eos {
            while let Some(&index) = self.update_queue.front() {
                if let Some(sample) = self.samples.get_mut(index) {
                    sample.update_hr = if sample.position != 0 {
                        S_OK
                    } else {
                        MS_S_ENDOFSTREAM
                    };
                }
                self.finish_update(index);
            }
        }
    }
}

/// `10000000` in `stream_time_from_position`: 100-nanosecond units per second.
const STREAM_TIME_UNITS_PER_SEC: u32 = 10_000_000;

/// Converts a byte position in the stream to a stream time, as `stream_time_from_position` does.
/// The rate is non-zero because Wine divides by it. Wine's `DWORD` arithmetic is unsigned 32-bit,
/// so the product with `STREAM_TIME_UNITS_PER_SEC` and the rounding sum wrap; the port keeps the
/// wrap because the results Wine produces depend on it.
pub fn stream_time_from_position(
    start_time: i64,
    position: u32,
    avg_bytes_per_sec: NonZeroU32,
) -> i64 {
    let avg = avg_bytes_per_sec.get();
    let units = position
        .wrapping_mul(STREAM_TIME_UNITS_PER_SEC)
        .wrapping_add(avg / 2)
        / avg;
    start_time.wrapping_add(i64::from(units))
}

#[cfg(test)]
mod tests {
    use super::AudioMediaStream;
    use crate::audio_data::WaveFormat;
    use crate::{E_INVALIDARG, E_POINTER, MS_E_NOSTREAM, S_FALSE, S_OK, VFW_E_ALREADY_CONNECTED};

    fn pcm_format() -> WaveFormat {
        WaveFormat::default()
    }

    #[test]
    fn get_format_requires_a_connection_and_non_null_output() {
        let stream = AudioMediaStream::default();
        assert_eq!(stream.get_format(None), E_POINTER);

        let mut output = WaveFormat {
            format_tag: 0xdead,
            ..WaveFormat::default()
        };
        assert_eq!(stream.get_format(Some(&mut output)), MS_E_NOSTREAM);
        assert_eq!(output.format_tag, 0xdead);
    }

    #[test]
    fn requested_format_must_match_the_connection_exactly() {
        let mut stream = AudioMediaStream::default();
        let requested = pcm_format();
        assert_eq!(stream.set_format(None), E_POINTER);

        let non_pcm = WaveFormat {
            format_tag: 2,
            ..requested
        };
        assert_eq!(stream.set_format(Some(&non_pcm)), E_INVALIDARG);
        assert_eq!(stream.set_format(Some(&requested)), S_OK);

        let mut different = requested;
        different.samples_per_sec = 22_050;
        assert_eq!(stream.set_format(Some(&different)), E_INVALIDARG);
        assert_eq!(stream.connect(&different), E_INVALIDARG);
        assert_eq!(stream.connect(&requested), S_OK);
        assert_eq!(stream.connect(&requested), VFW_E_ALREADY_CONNECTED);

        let mut output = WaveFormat::default();
        assert_eq!(stream.get_format(Some(&mut output)), S_OK);
        assert_eq!(output, requested);
        assert_eq!(stream.set_format(Some(&different)), E_INVALIDARG);
    }

    #[test]
    fn disconnect_preserves_the_requested_format_for_reconnection() {
        let mut stream = AudioMediaStream::default();
        let requested = pcm_format();
        assert_eq!(stream.set_format(Some(&requested)), S_OK);
        assert_eq!(stream.disconnect(), S_FALSE);
        assert_eq!(stream.connect(&requested), S_OK);
        assert_eq!(stream.disconnect(), S_OK);
        assert_eq!(stream.disconnect(), S_FALSE);
        assert_eq!(stream.connect(&requested), S_OK);

        let mut different = requested;
        different.channels = 2;
        assert_eq!(stream.connect(&different), VFW_E_ALREADY_CONNECTED);
        assert_eq!(stream.disconnect(), S_OK);
        assert_eq!(stream.connect(&different), E_INVALIDARG);
    }
}
