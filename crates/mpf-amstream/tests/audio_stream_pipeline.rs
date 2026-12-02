//! Public-API regressions for Wine dlls/amstream/audiostream.c.
use mpf_amstream::audio::{MediaType, WAVEFORMATEX_SIZE};
use mpf_amstream::audio_data::{AudioData, WaveFormat};
use mpf_amstream::audio_stream::{
    AudioMediaStream, FilterState, PinDirection, SampleError, SampleId, StreamType, SSUPDATE_ASYNC,
};
use mpf_amstream::*;

fn running() -> AudioMediaStream<'static> {
    let mut stream = AudioMediaStream::default();
    let format = WaveFormat {
        avg_bytes_per_sec: 10_000_000,
        ..WaveFormat::default()
    };
    assert_eq!(stream.connect(&format), S_OK);
    assert_eq!(stream.set_state(FilterState::Running), S_OK);
    stream
}

fn sample(stream: &mut AudioMediaStream<'static>, size: u32) -> SampleId {
    let mut data = AudioData::default();
    assert_eq!(data.set_buffer(size, None), S_OK);
    stream.create_sample(data).expect("sample")
}

fn bytes(stream: &mut AudioMediaStream<'_>, id: SampleId) -> (Vec<u8>, u32) {
    let info = stream
        .sample_audio_data_mut(id)
        .expect("sample data")
        .get_info()
        .expect("buffer");
    (info.data.to_vec(), info.actual_data)
}

#[test]
fn updates_span_receives_and_preserve_fifo_and_timestamps() {
    let mut s = running();
    let a = sample(&mut s, 4);
    let b = sample(&mut s, 2);
    assert_eq!(s.completion_status(a, 0), S_OK);
    assert_eq!(s.sample_times(a), Ok((0, 0)));
    assert_eq!(s.new_segment(100), S_OK);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.update_sample(b, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_E_BUSY);
    assert_eq!(s.sample_audio_data_mut(a).err(), Some(SampleError::Busy));
    assert_eq!(s.receive(&[1, 2], Some(10)), S_OK);
    assert_eq!(s.completion_status(a, 0), MS_S_PENDING);
    assert_eq!(s.sample_times(a), Ok((110, 112)));
    assert_eq!(s.receive(&[3, 4, 5, 6], Some(20)), S_OK);
    assert_eq!(bytes(&mut s, a), (vec![1, 2, 3, 4], 4));
    assert_eq!(bytes(&mut s, b), (vec![5, 6], 2));
    assert_eq!(s.sample_times(a), Ok((110, 122)));
    assert_eq!(s.sample_times(b), Ok((122, 124)));
}

#[test]
fn receive_before_update_keeps_remainder_for_next_update() {
    let mut s = running();
    let a = sample(&mut s, 2);
    assert_eq!(s.receive(&[1, 2, 3, 4], Some(-10)), S_OK);
    assert_eq!(s.update_sample(a, 0), S_OK);
    assert_eq!(bytes(&mut s, a), (vec![1, 2], 2));
    assert_eq!(s.sample_times(a), Ok((-10, -8)));
    assert_eq!(s.update_sample(a, 0), S_OK);
    assert_eq!(bytes(&mut s, a), (vec![3, 4], 2));
    assert_eq!(s.sample_times(a), Ok((-8, -6)));
}

#[test]
fn eos_finishes_partial_and_empty_updates_differently() {
    let mut s = running();
    let a = sample(&mut s, 4);
    let b = sample(&mut s, 4);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.update_sample(b, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.receive(&[7, 8], None), S_OK);
    assert_eq!(s.end_of_stream(), S_OK);
    assert_eq!(s.completion_status(a, 0), S_OK);
    assert_eq!(s.completion_status(b, 0), MS_S_ENDOFSTREAM);
    assert_eq!(bytes(&mut s, a), (vec![7, 8, 0, 0], 2));
    assert_eq!(bytes(&mut s, b).1, 0);
    assert_eq!(s.end_of_stream(), E_FAIL);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_ENDOFSTREAM);
    assert_eq!(bytes(&mut s, a).1, 0);
    // Starting another update does not reset the old times if no bytes arrive.
    assert_eq!(s.sample_times(a), Ok((0, 2)));
}

#[test]
fn flush_discards_receives_but_not_pending_updates_or_partial_bytes() {
    let mut s = running();
    let a = sample(&mut s, 4);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.receive(&[1, 2], Some(10)), S_OK);
    assert!(!s.begin_flush());
    assert_eq!(s.receive(&[99], None), S_FALSE);
    assert_eq!(s.end_of_stream(), E_FAIL);
    assert_eq!(s.completion_status(a, 0), MS_S_PENDING);
    assert_eq!(s.end_flush(), S_OK);
    assert_eq!(s.receive(&[3, 4, 99], Some(20)), S_OK);
    assert!(!s.begin_flush());
    assert_eq!(s.end_flush(), S_OK);
    assert_eq!(bytes(&mut s, a), (vec![1, 2, 3, 4], 4));
    assert_eq!(s.sample_times(a), Ok((10, 22)));
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.end_of_stream(), S_OK);
    assert_eq!(s.completion_status(a, 0), MS_S_ENDOFSTREAM);
    assert!(s.begin_flush());
    assert!(!s.begin_flush());
}

#[test]
fn stopped_flushes_only_receives_and_leaving_stopped_resets_eos() {
    let mut s = running();
    let a = sample(&mut s, 2);
    assert_eq!(s.receive(&[9, 9], None), S_OK);
    assert_eq!(s.set_state(FilterState::Stopped), S_OK);
    assert_eq!(s.receive(&[], None), VFW_E_WRONG_STATE);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_E_NOTRUNNING);
    assert_eq!(s.set_state(FilterState::Paused), S_OK);
    assert_eq!(s.receive(&[1], None), S_OK);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_E_NOTRUNNING);
    assert_eq!(s.set_state(FilterState::Running), S_OK);
    assert_eq!(s.update_sample(a, SSUPDATE_ASYNC), MS_S_PENDING);
    assert_eq!(s.set_state(FilterState::Stopped), S_OK);
    assert_eq!(s.completion_status(a, 0), MS_S_PENDING);
    assert_eq!(s.end_of_stream(), S_OK);
    assert_eq!(s.set_state(FilterState::Running), S_OK);
    assert_eq!(s.end_of_stream(), S_OK);
}

#[test]
fn validation_precedence_and_unconnected_updates() {
    let mut s = AudioMediaStream::default();
    let uninit = s.create_sample(AudioData::default()).expect("sample");
    assert_eq!(s.update_sample(uninit, 2), MS_E_NOTINIT);
    let a = sample(&mut s, 2);
    assert_eq!(s.update_sample(a, 2), E_NOTIMPL);
    assert_eq!(s.update_sample(a, 1), MS_E_NOTRUNNING);
    assert_eq!(s.set_state(FilterState::Running), S_OK);
    assert_eq!(s.update_sample(a, 1), MS_S_ENDOFSTREAM);
    assert_eq!(s.completion_status(a, 0), S_OK);
    assert_eq!(s.completion_status(a, 1), E_NOTIMPL);
    assert_eq!(s.connect(&WaveFormat::default()), S_OK);
    assert_eq!(s.update_sample(a, 1), MS_S_PENDING);
    assert_eq!(s.disconnect(), S_OK);
    assert_eq!(s.update_sample(a, 1), MS_S_ENDOFSTREAM); // Before the busy check.
    assert_eq!(s.end_of_stream(), S_OK);
    assert_eq!(s.completion_status(a, 0), MS_S_ENDOFSTREAM);
}

#[test]
fn pending_synchronous_call_is_explicitly_nonblocking_in_this_model() {
    let mut s = running();
    let a = sample(&mut s, 1);
    assert_eq!(s.update_sample(a, 0), MS_S_PENDING);
    assert_eq!(s.receive(&[42], None), S_OK);
    assert_eq!(s.completion_status(a, 0), S_OK);
}

#[test]
fn empty_receive_does_not_pin_the_start_time_of_a_pending_sample() {
    let mut s = running();
    let a = sample(&mut s, 1);
    assert_eq!(s.update_sample(a, 1), MS_S_PENDING);
    assert_eq!(s.receive(&[], Some(10)), S_OK);
    assert_eq!(s.sample_times(a), Ok((10, 10)));
    assert_eq!(s.receive(&[1], Some(20)), S_OK);
    assert_eq!(s.sample_times(a), Ok((20, 21)));
}

#[test]
fn information_pin_identity_and_connection_check_order() {
    let mut s = AudioMediaStream::default();
    assert_eq!(s.get_information(), (Guid::default(), StreamType::Read));
    assert_eq!(s.initialize(MEDIATYPE_AUDIO, StreamType::Write), S_OK);
    assert_eq!(s.get_information(), (MEDIATYPE_AUDIO, StreamType::Write));
    assert_eq!(s.query_direction(), PinDirection::Input);
    assert_eq!(s.query_id(), "I{A35FF56B-9FDA-11D0-8FDF-00C04FD9189D}");
    let mut mt = MediaType {
        majortype: MEDIATYPE_AUDIO,
        formattype: FORMAT_WAVEFORMATEX,
        cb_format: WAVEFORMATEX_SIZE,
        format_tag: 1,
    };
    let format = WaveFormat::default();
    assert_eq!(
        s.receive_connection(&mt, &format, PinDirection::Input),
        VFW_E_INVALID_DIRECTION
    );
    assert_eq!(
        s.receive_connection(&mt, &format, PinDirection::Output),
        S_OK
    );
    assert_eq!(
        s.receive_connection(&mt, &format, PinDirection::Input),
        VFW_E_ALREADY_CONNECTED
    );
    mt.cb_format = 17;
    assert_eq!(
        s.receive_connection(&mt, &format, PinDirection::Input),
        VFW_E_TYPE_NOT_ACCEPTED
    );
    mt.cb_format = 18;
    mt.format_tag = 2;
    assert_eq!(
        s.receive_connection(&mt, &format, PinDirection::Input),
        E_INVALIDARG
    );
}

#[test]
fn enumeration_is_fixed_independent_clonable_and_skip_wraps() {
    let mut s = running();
    assert_eq!(s.disconnect(), S_OK);
    let custom = WaveFormat {
        samples_per_sec: 48_000,
        ..WaveFormat::default()
    };
    assert_eq!(s.set_format(Some(&custom)), S_OK);
    let mut e = s.enum_media_types();
    assert_eq!(e.next_types(0), (S_OK, None));
    let (hr, mt) = e.next_types(2);
    assert_eq!(hr, S_FALSE);
    let mt = mt.expect("one media type");
    assert_eq!(mt.format, WaveFormat::default());
    assert_eq!(mt.media_type.majortype, MEDIATYPE_AUDIO);
    assert_eq!(mt.media_type.formattype, FORMAT_WAVEFORMATEX);
    assert_eq!(mt.media_type.cb_format, 18);
    assert_eq!(mt.subtype, Guid::default());
    assert!(mt.fixed_size_samples);
    assert!(!mt.temporal_compression);
    assert_eq!(mt.sample_size, 2);
    let mut copy = e.clone();
    assert_eq!(e.next_types(1), (S_FALSE, None));
    assert_eq!(e.reset(), S_OK);
    assert_eq!(e.next_types(1).0, S_OK);
    assert_eq!(copy.next_types(1), (S_FALSE, None));
    assert_eq!(copy.skip(u32::MAX), S_OK);
    assert_eq!(copy.next_types(1).0, S_OK);
    assert_eq!(s.enum_media_types().next_types(1).0, S_OK);
}
