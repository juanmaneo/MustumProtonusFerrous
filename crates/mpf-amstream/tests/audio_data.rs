use mpf_amstream::audio_data::{AudioData, WaveFormat};
use mpf_amstream::{E_INVALIDARG, S_OK};

#[test]
fn rejected_replacement_preserves_existing_buffer_and_metadata() {
    let mut audio_data = AudioData::default();
    assert_eq!(
        audio_data.set_buffer(8, None),
        S_OK,
        "initial buffer should be allocated"
    );
    assert_eq!(
        audio_data.set_actual(5),
        S_OK,
        "valid byte count should be recorded"
    );

    assert_eq!(
        audio_data.set_buffer(0, None),
        E_INVALIDARG,
        "zero-sized buffer should be rejected"
    );

    let info = audio_data
        .get_info()
        .expect("original buffer should remain installed");
    assert_eq!(
        info.length, 8,
        "rejected replacement should preserve original length"
    );
    assert_eq!(
        info.actual_data, 5,
        "rejected replacement should preserve valid-byte count"
    );
}

#[test]
fn replacement_does_not_change_wave_format() {
    let mut audio_data = AudioData::default();
    let current_format = WaveFormat {
        channels: 2,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 192_000,
        block_align: 4,
        ..WaveFormat::default()
    };
    assert_eq!(
        audio_data.set_format(Some(&current_format)),
        S_OK,
        "PCM format should be accepted"
    );
    assert_eq!(audio_data.set_buffer(16, None), S_OK);

    let mut actual_format = WaveFormat::default();
    assert_eq!(
        audio_data.get_format(Some(&mut actual_format)),
        S_OK,
        "format should remain queryable"
    );
    assert_eq!(
        actual_format, current_format,
        "buffer replacement should not mutate the format"
    );
}
