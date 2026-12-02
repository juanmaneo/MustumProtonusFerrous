//! Buffer state and metadata behavior from Wine's `IAudioData` implementation in `audiodata.c`.

use crate::audio::WAVE_FORMAT_PCM;
use crate::{Hresult, E_INVALIDARG, E_OUTOFMEMORY, E_POINTER, MS_E_NOTINIT, S_OK};

#[derive(Debug)]
enum Buffer<'a> {
    Borrowed(&'a mut [u8]),
    Owned(Vec<u8>),
}

fn reserve_exact(data: &mut Vec<u8>, size: usize) -> Result<(), Hresult> {
    data.try_reserve_exact(size).map_err(|_| E_OUTOFMEMORY)
}

fn allocate_buffer(
    size: usize,
    reserve: impl FnOnce(&mut Vec<u8>, usize) -> Result<(), Hresult>,
) -> Result<Vec<u8>, Hresult> {
    let mut data = Vec::new();
    match reserve(&mut data, size) {
        Ok(()) => {}
        Err(error) => return Err(error),
    }
    data.resize(size, 0);
    Ok(data)
}

impl Buffer<'_> {
    fn as_mut_slice(&mut self) -> &mut [u8] {
        match self {
            Self::Borrowed(data) => data,
            Self::Owned(data) => data,
        }
    }
}

/// The fixed-size fields of a `WAVEFORMATEX` used by `IAudioData`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveFormat {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub extra_size: u16,
}

impl Default for WaveFormat {
    fn default() -> Self {
        Self {
            format_tag: WAVE_FORMAT_PCM,
            channels: 1,
            samples_per_sec: 11_025,
            avg_bytes_per_sec: 22_050,
            block_align: 2,
            bits_per_sample: 16,
            extra_size: 0,
        }
    }
}

/// The fields returned by `IAudioData::GetInfo`.
#[derive(Debug, PartialEq, Eq)]
pub struct AudioDataInfo<'a> {
    /// The configured buffer size.
    pub length: u32,
    /// Mutable access to the configured data buffer.
    pub data: &'a mut [u8],
    /// The number of bytes marked valid by `set_actual`.
    pub actual_data: u32,
}

/// A portable model of Wine's `AMAudioDataImpl` buffer state.
///
/// The backing storage is either Rust-owned (when `set_buffer` receives `None`) or borrowed from
/// the caller. For a borrowed buffer, the slice must be at least as large as the requested size;
/// a shorter slice is rejected to preserve Rust's memory-safety guarantees.
#[derive(Debug, Default)]
pub struct AudioData<'a> {
    size: u32,
    data: Option<Buffer<'a>>,
    actual_data: u32,
    wave_format: WaveFormat,
}

impl<'a> AudioData<'a> {
    /// Configures the data buffer, matching `IAudioData::SetBuffer`.
    ///
    /// `None` requests an internally allocated buffer; `Some` uses the caller's mutable slice.
    /// As in Wine, a zero-sized buffer returns `E_INVALIDARG`.
    pub fn set_buffer(&mut self, size: u32, data: Option<&'a mut [u8]>) -> Hresult {
        self.set_buffer_with_allocator(size, data, |size| allocate_buffer(size, reserve_exact))
    }

    fn set_buffer_with_allocator(
        &mut self,
        size: u32,
        data: Option<&'a mut [u8]>,
        allocate: fn(usize) -> Result<Vec<u8>, Hresult>,
    ) -> Hresult {
        if size == 0 {
            return E_INVALIDARG;
        }
        if data.as_ref().is_some_and(|data| data.len() < size as usize) {
            return E_INVALIDARG;
        }

        // Wine releases the old owned buffer before installing the new one.
        self.data = None;
        self.size = size;

        self.data = match data {
            Some(data) => Some(Buffer::Borrowed(data)),
            None => {
                let data = match allocate(size as usize) {
                    Ok(data) => data,
                    Err(error) => return error,
                };
                Some(Buffer::Owned(data))
            }
        };

        S_OK
    }

    /// Returns the configured length, data buffer, and actual-data count.
    ///
    /// Wine returns `MS_E_NOTINIT` until a buffer pointer has been installed.
    pub fn get_info(&mut self) -> Result<AudioDataInfo<'_>, Hresult> {
        let Some(data) = self.data.as_mut() else {
            return Err(MS_E_NOTINIT);
        };

        Ok(AudioDataInfo {
            length: self.size,
            data: &mut data.as_mut_slice()[..self.size as usize],
            actual_data: self.actual_data,
        })
    }

    /// Copies the current `WAVEFORMATEX` to the caller, matching `IAudioData::GetFormat`.
    pub fn get_format(&self, output: Option<&mut WaveFormat>) -> Hresult {
        let Some(output) = output else {
            return E_POINTER;
        };
        *output = self.wave_format;
        S_OK
    }

    /// Stores a PCM `WAVEFORMATEX`, matching `IAudioData::SetFormat`.
    ///
    /// Wine checks only the pointer and format tag; the other PCM fields are copied unchanged.
    pub fn set_format(&mut self, format: Option<&WaveFormat>) -> Hresult {
        let Some(format) = format else {
            return E_POINTER;
        };
        if format.format_tag != WAVE_FORMAT_PCM {
            return E_INVALIDARG;
        }
        self.wave_format = *format;
        S_OK
    }

    /// Sets the number of valid bytes, matching `IAudioData::SetActual`.
    pub fn set_actual(&mut self, data_valid: u32) -> Hresult {
        if data_valid > self.size {
            return E_INVALIDARG;
        }

        self.actual_data = data_valid;
        S_OK
    }
}

#[cfg(test)]
mod tests {
    use super::{allocate_buffer, reserve_exact, AudioData, WaveFormat};
    use crate::{E_INVALIDARG, E_POINTER, MS_E_NOTINIT, S_OK};

    #[test]
    fn reservation_failure_maps_to_out_of_memory() {
        assert_eq!(
            allocate_buffer(usize::MAX, reserve_exact),
            Err(crate::E_OUTOFMEMORY)
        );
    }

    #[test]
    fn get_info_requires_an_initialized_buffer() {
        let mut audio_data = AudioData::default();
        assert_eq!(audio_data.get_info().unwrap_err(), MS_E_NOTINIT);
    }

    #[test]
    fn set_buffer_allocates_and_reports_wine_metadata() {
        let mut audio_data = AudioData::default();
        assert_eq!(audio_data.set_buffer(100, None), S_OK);
        {
            let info = audio_data.get_info().unwrap();
            assert_eq!(info.length, 100);
            assert_eq!(info.data.len(), 100);
            assert_eq!(info.actual_data, 0);
        }

        assert_eq!(audio_data.set_buffer(0, None), E_INVALIDARG);
        let info = audio_data.get_info().unwrap();
        assert_eq!(info.length, 100);
    }

    #[test]
    fn set_buffer_rejects_a_slice_shorter_than_the_declared_size() {
        let mut audio_data = AudioData::default();
        let mut buffer = [0u8; 3];
        assert_eq!(audio_data.set_buffer(4, Some(&mut buffer)), E_INVALIDARG);
        assert_eq!(audio_data.get_info().unwrap_err(), MS_E_NOTINIT);
    }

    #[test]
    fn set_buffer_reports_allocation_failure() {
        let mut audio_data = AudioData::default();
        assert_eq!(
            audio_data.set_buffer_with_allocator(4, None, |_| Err(crate::E_OUTOFMEMORY)),
            crate::E_OUTOFMEMORY
        );
        assert_eq!(audio_data.get_info().unwrap_err(), MS_E_NOTINIT);
    }

    #[test]
    fn failed_replacement_discards_previous_buffer() {
        let mut audio_data = AudioData::default();
        assert_eq!(audio_data.set_buffer(8, None), S_OK);
        assert_eq!(audio_data.set_actual(5), S_OK);

        assert_eq!(
            audio_data.set_buffer_with_allocator(16, None, |_| Err(crate::E_OUTOFMEMORY)),
            crate::E_OUTOFMEMORY
        );
        assert_eq!(audio_data.get_info().unwrap_err(), MS_E_NOTINIT);
    }

    #[test]
    fn failed_replacement_does_not_change_wave_format() {
        let mut audio_data = AudioData::default();
        let current_format = WaveFormat {
            channels: 2,
            samples_per_sec: 48_000,
            avg_bytes_per_sec: 192_000,
            block_align: 4,
            ..WaveFormat::default()
        };
        assert_eq!(audio_data.set_format(Some(&current_format)), S_OK);
        assert_eq!(
            audio_data.set_buffer_with_allocator(16, None, |_| Err(crate::E_OUTOFMEMORY)),
            crate::E_OUTOFMEMORY
        );

        let mut actual_format = WaveFormat::default();
        assert_eq!(audio_data.get_format(Some(&mut actual_format)), S_OK);
        assert_eq!(actual_format, current_format);
    }

    #[test]
    fn set_buffer_uses_caller_storage() {
        let mut audio_data = AudioData::default();
        let mut buffer = [0u8; 4];
        assert_eq!(
            audio_data.set_buffer(buffer.len() as u32, Some(&mut buffer)),
            S_OK
        );

        let info = audio_data.get_info().unwrap();
        info.data[2] = 0x5a;
        assert_eq!(info.length, 4);
        assert_eq!(info.data[2], 0x5a);
    }

    #[test]
    fn get_format_requires_a_non_null_output_and_returns_the_wine_default() {
        let audio_data = AudioData::default();
        assert_eq!(audio_data.get_format(None), E_POINTER);

        let mut format = WaveFormat {
            format_tag: 0xdead,
            channels: 0xdead,
            samples_per_sec: 0xdead_beef,
            avg_bytes_per_sec: 0xdead_beef,
            block_align: 0xdead,
            bits_per_sample: 0xdead,
            extra_size: 0xdead,
        };
        assert_eq!(audio_data.get_format(Some(&mut format)), S_OK);
        assert_eq!(
            format,
            WaveFormat {
                format_tag: 1,
                channels: 1,
                samples_per_sec: 11_025,
                avg_bytes_per_sec: 22_050,
                block_align: 2,
                bits_per_sample: 16,
                extra_size: 0,
            }
        );
    }

    #[test]
    fn set_format_accepts_pcm_copies_all_fields_and_rejects_other_tags() {
        let mut audio_data = AudioData::default();
        assert_eq!(audio_data.set_format(None), E_POINTER);

        let mut format = WaveFormat {
            format_tag: 0xFFFE,
            channels: 2,
            samples_per_sec: 44_100,
            avg_bytes_per_sec: 176_400,
            block_align: 4,
            bits_per_sample: 16,
            extra_size: 22,
        };
        assert_eq!(audio_data.set_format(Some(&format)), E_INVALIDARG);

        format.format_tag = 1;
        format.extra_size = 0;
        assert_eq!(audio_data.set_format(Some(&format)), S_OK);

        let mut actual = WaveFormat::default();
        assert_eq!(audio_data.get_format(Some(&mut actual)), S_OK);
        assert_eq!(actual, format);
    }

    #[test]
    fn set_actual_checks_capacity_and_can_be_reset() {
        let mut audio_data = AudioData::default();

        // Wine permits setting zero actual bytes before a buffer is configured.
        assert_eq!(audio_data.set_actual(0), S_OK);
        assert_eq!(audio_data.set_buffer(100, None), S_OK);
        assert_eq!(audio_data.set_actual(101), E_INVALIDARG);
        assert_eq!(audio_data.set_actual(100), S_OK);
        assert_eq!(audio_data.get_info().unwrap().actual_data, 100);
        assert_eq!(audio_data.set_actual(0), S_OK);
        assert_eq!(audio_data.get_info().unwrap().actual_data, 0);
    }
}
