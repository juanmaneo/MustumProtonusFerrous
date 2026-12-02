//! Validation order in audio_sample_Update, before entering the streaming critical section.
use mpf_amstream::audio_data::{AudioData, WaveFormat};
use mpf_amstream::audio_stream::{AudioMediaStream, FilterState, SampleError};
use mpf_amstream::*;

#[test]
fn event_and_apc_rejections_follow_get_info_but_precede_state_checks() {
    let mut stream = AudioMediaStream::default();
    let sample = stream.create_sample(AudioData::default()).expect("sample");
    assert_eq!(
        stream.update_sample_with_completion(sample, 2, true, true),
        MS_E_NOTINIT
    );
    assert_eq!(
        stream
            .sample_audio_data_mut(sample)
            .expect("data")
            .set_buffer(2, None),
        S_OK
    );
    assert_eq!(
        stream.update_sample_with_completion(sample, 2, true, true),
        E_INVALIDARG
    );
    for (event, apc) in [(true, false), (false, true)] {
        assert_eq!(
            stream.update_sample_with_completion(sample, 0, event, apc),
            E_NOTIMPL
        );
    }
    assert_eq!(
        stream.update_sample_with_completion(sample, 2, false, false),
        E_NOTIMPL
    );
    assert_eq!(
        stream.update_sample_with_completion(sample, 0, false, false),
        MS_E_NOTRUNNING
    );
}

#[test]
fn flushing_does_not_reject_updates_and_eos_does_not_reject_receives() {
    let mut stream = AudioMediaStream::default();
    assert_eq!(stream.connect(&WaveFormat::default()), S_OK);
    assert_eq!(stream.set_state(FilterState::Running), S_OK);
    let mut data = AudioData::default();
    assert_eq!(data.set_buffer(1, None), S_OK);
    let sample = stream.create_sample(data).expect("sample");
    assert!(!stream.begin_flush());
    assert_eq!(
        stream.update_sample_with_completion(sample, 1, false, false),
        MS_S_PENDING
    );
    assert_eq!(stream.end_flush(), S_OK);
    assert_eq!(stream.end_of_stream(), S_OK);
    assert_eq!(stream.receive(&[5], None), S_OK);
    assert_eq!(stream.update_sample(sample, 1), S_OK);
    let info = stream
        .sample_audio_data_mut(sample)
        .expect("data")
        .get_info()
        .expect("buffer");
    assert_eq!(info.data, &[5]);
    assert_eq!(info.actual_data, 1);
}

#[test]
fn sample_error_codes_and_out_of_range_handle_are_typed() {
    assert_eq!(SampleError::InvalidSample.hresult(), E_INVALIDARG);
    assert_eq!(SampleError::OutOfMemory.hresult(), E_OUTOFMEMORY);
    assert_eq!(SampleError::Busy.hresult(), MS_E_BUSY);
    let mut source = AudioMediaStream::default();
    let sample = source.create_sample(AudioData::default()).expect("sample");
    let mut empty = AudioMediaStream::default();
    assert_eq!(empty.sample_times(sample), Err(SampleError::InvalidSample));
    assert_eq!(
        empty.sample_audio_data_mut(sample).err(),
        Some(SampleError::InvalidSample)
    );
    assert_eq!(empty.update_sample(sample, 0), E_INVALIDARG);
    assert_eq!(empty.completion_status(sample, 0), E_INVALIDARG);
}
