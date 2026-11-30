//! Format negotiation and connection state from `audiostream.c`'s audio stream.

use std::num::NonZeroU32;

use crate::audio::WAVE_FORMAT_PCM;
use crate::audio_data::WaveFormat;
use crate::{
    Hresult, E_INVALIDARG, E_POINTER, MS_E_NOSTREAM, S_FALSE, S_OK, VFW_E_ALREADY_CONNECTED,
};

/// The format state used by `IAudioMediaStream::GetFormat/SetFormat` and the audio sink.
#[derive(Debug, Default)]
pub struct AudioMediaStream {
    requested_format: Option<WaveFormat>,
    connected_format: Option<WaveFormat>,
}

impl AudioMediaStream {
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

    /// Attaches an already-negotiated PCM connection to this stream.
    pub fn connect(&mut self, format: &WaveFormat) -> Hresult {
        if format.format_tag != WAVE_FORMAT_PCM {
            return E_INVALIDARG;
        }
        if self.connected_format.is_some() {
            return VFW_E_ALREADY_CONNECTED;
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
