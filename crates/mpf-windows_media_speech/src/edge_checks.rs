//! Expectations below cite Wine's dlls/windows.media.speech sources and tests/speech.c.
//! Tests of documented Rust safety/ownership adaptations are identified separately.
use super::*;
use async_info::{AsyncInfo, AsyncStatus};
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[test]
fn activation_names_are_case_sensitive_and_nul_terminated() {
    // main.c DllGetActivationFactory uses wcscmp; tests/speech.c 811, 885, 893.
    for name in [
        activation::RECOGNIZER,
        activation::LIST_CONSTRAINT,
        activation::SYNTHESIZER,
    ] {
        assert_eq!(activation::get_activation_factory(name), S_OK);
        assert_eq!(
            activation::get_activation_factory(&format!("{name}\0suffix")),
            S_OK
        );
        assert_eq!(
            activation::get_activation_factory(&name.to_lowercase()),
            CLASS_E_CLASSNOTAVAILABLE
        );
        assert_eq!(
            activation::get_activation_factory(&format!("{name}x")),
            CLASS_E_CLASSNOTAVAILABLE
        );
    }
    assert_eq!(
        activation::get_activation_factory(""),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(activation::get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
}

#[test]
fn async_started_completed_closed_and_null_assignment() {
    // async.c async_impl_* and async_info_*; tests/speech.c 420–446, 1466–1536.
    let mut op = AsyncInfo::<u32>::default();
    assert_eq!(op.id(), (S_OK, 1));
    assert_eq!(op.status(), (S_OK, AsyncStatus::Started));
    assert_eq!(op.error_code(), (S_OK, S_OK));
    assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.get_completed(), (S_OK, false));
    assert_eq!(op.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(op.put_completed(None), S_OK);
    assert_eq!(op.put_completed(None), E_ILLEGAL_DELEGATE_ASSIGNMENT);
    assert_eq!(op.get_completed(), (S_OK, false));
    op.complete(S_OK, Some(0));
    assert_eq!(op.status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(op.get_result(), Ok(Some(&0)));
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.id(), (E_ILLEGAL_METHOD_CALL, 1));
    assert_eq!(op.status(), (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed));
    assert_eq!(
        op.error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.put_completed(None), E_ILLEGAL_METHOD_CALL);
    assert_eq!(op.get_completed(), (E_ILLEGAL_METHOD_CALL, false));
    // Wine returns this despite the Windows expectation marked todo_wine at speech.c 1958.
    assert_eq!(op.cancel(), E_ILLEGAL_METHOD_CALL);
}

#[test]
fn async_handlers_before_and_after_completion() {
    // async.c async_impl_put_Completed/async_info_complete clear the handler before Invoke.
    // tests/speech.c 1610 and 2040 explicitly close the operation from its handler.
    for late in [false, true] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let observed = calls.clone();
        let mut op = AsyncInfo::<u32>::new();
        if late {
            op.complete(S_OK, Some(0));
        }
        assert_eq!(
            op.put_completed(Some(Box::new(move |status, op| {
                observed.borrow_mut().push(status);
                assert_eq!(op.get_completed(), (S_OK, false));
                assert_eq!(op.get_result(), Ok(Some(&0)));
                assert_eq!(op.put_completed(None), E_ILLEGAL_DELEGATE_ASSIGNMENT);
                assert_eq!(op.close(), S_OK);
            }))),
            S_OK
        );
        if !late {
            assert_eq!(op.get_completed(), (S_OK, true));
            assert_eq!(op.put_completed(None), E_ILLEGAL_DELEGATE_ASSIGNMENT);
            op.complete(S_OK, Some(0));
        }
        assert_eq!(*calls.borrow(), [AsyncStatus::Completed]);
        assert_eq!(op.status(), (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed));
        op.complete(S_OK, None);
        assert_eq!(calls.borrow().len(), 1);
    }
}

#[test]
fn async_pending_error_cancel_and_completion_after_close() {
    // async.c async_info_complete: only the initial STATUS_PENDING defers completion;
    // cancellation does not prevent a later callback overwriting Canceled, but Closed is kept.
    let mut op = AsyncInfo::<bool>::new();
    assert!(op.start(|called_async| {
        assert!(!called_async);
        (STATUS_PENDING, None)
    }));
    assert_eq!(op.status(), (S_OK, AsyncStatus::Started));
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.status(), (S_OK, AsyncStatus::Canceled));
    assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
    op.finish(|| (E_NOTIMPL, None));
    assert_eq!(op.status(), (S_OK, AsyncStatus::Error));
    assert_eq!(op.error_code(), (S_OK, E_NOTIMPL));
    assert_eq!(op.get_result(), Err(E_NOTIMPL));
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.status(), (S_OK, AsyncStatus::Error));
    assert_eq!(
        op.put_completed(Some(Box::new(|status, _| assert_eq!(
            status,
            AsyncStatus::Error
        )))),
        S_OK
    );
    assert_eq!(op.close(), S_OK);

    let mut op = AsyncInfo::<bool>::new();
    assert!(!op.start(|called_async| {
        assert!(!called_async);
        (S_OK, Some(true))
    }));
    assert_eq!(op.get_result(), Ok(Some(&true)));
    assert_eq!(op.put_completed(None), S_OK);
    let mut op = AsyncInfo::<()>::new();
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(
        op.put_completed(Some(Box::new(|status, _| assert_eq!(
            status,
            AsyncStatus::Canceled
        )))),
        S_OK
    );
    assert_eq!(op.close(), S_OK);

    let mut op = AsyncInfo::<()>::new();
    assert_eq!(
        op.put_completed(Some(Box::new(|status, op| {
            assert_eq!(status, AsyncStatus::Closed);
            assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
        }))),
        S_OK
    );
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.get_completed(), (E_ILLEGAL_METHOD_CALL, true));
    op.complete(S_OK, None);
    assert_eq!(op.status(), (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed));
    assert_eq!(op.get_completed(), (E_ILLEGAL_METHOD_CALL, false));
}

#[test]
fn event_registration_removal_and_order() {
    // event_handlers.c next_token=1, list_add_tail, notify and remove;
    // tests/speech.c 1430–1451: NULL handlers invalid, tokens set, removal succeeds.
    let mut events = event_handlers::EventHandlers::new();
    assert!(events.is_empty());
    assert_eq!(events.append(None), Err(E_INVALIDARG));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let first_seen = seen.clone();
    let a = events
        .append(Some(Box::new(move |value| {
            first_seen.borrow_mut().push((1, *value))
        })))
        .unwrap();
    let second_seen = seen.clone();
    let b = events
        .append(Some(Box::new(move |value| {
            second_seen.borrow_mut().push((2, *value))
        })))
        .unwrap();
    assert!(a >= 1 && b > a);
    assert_eq!(events.tokens(), [a, b]);
    assert_eq!(events.len(), 2);
    assert!(!events.is_empty());
    assert_eq!(format!("{events:?}"), "EventHandlers { len: 2 }");
    assert_eq!(events.notify(&7), S_OK);
    assert_eq!(*seen.borrow(), [(1, 7), (2, 7)]);
    assert_eq!(events.remove(a), S_OK);
    assert_eq!(events.remove(a), S_OK);
    assert_eq!(events.remove(0), S_OK);
    assert_eq!(events.notify(&8), S_OK);
    assert_eq!(*seen.borrow(), [(1, 7), (2, 7), (2, 8)]);
    let mut other = event_handlers::EventHandlers::default();
    let c = other.append(Some(Box::new(|_: &()| {}))).unwrap();
    assert!(c > b);
    assert_eq!(other.notify(&()), S_OK);
    assert_eq!(events.clear(), S_OK);
    assert_eq!(events.notify(&9), S_OK);
    assert!(events.is_empty());
}

#[test]
fn vectors_copy_identity_mutation_and_capacity() {
    // vector.c vector_hstring_* 464–660, create_copy 734–755; inspectable equivalents.
    let a = Arc::new(String::from("one"));
    let b = Arc::new(String::from("two"));
    let equal_b = Arc::new(String::from("two"));
    let mut v = vector::Vector::default();
    assert_eq!(v.size(), 0);
    assert_eq!(v.capacity(), 0);
    assert_eq!(v.get_at(0), Err(E_BOUNDS));
    assert_eq!(v.get_many(0, 0), Err(E_BOUNDS));
    assert_eq!(v.set_at(0, a.clone()), Err(E_BOUNDS));
    assert_eq!(v.remove_at(0), Err(E_BOUNDS));
    v.remove_at_end();
    // Deliberate safety divergence: C has no InsertAt bounds check.
    assert_eq!(v.insert_at(1, a.clone()), Err(E_BOUNDS));
    v.append(a.clone());
    assert_eq!(v.capacity(), 32);
    assert_eq!(v.insert_at(0, b.clone()), Ok(()));
    assert_eq!(v.index_of(&a), (true, 1));
    assert_eq!(v.index_of(&equal_b), (false, 0));
    assert_eq!(v.get_many(0, 0), Ok(Vec::new()));
    assert_eq!(v.get_many(0, 1), Ok(vec![b.clone()]));
    assert_eq!(v.get_many(1, usize::MAX), Ok(vec![a.clone()]));
    assert_eq!(v.get_many(2, 1), Err(E_BOUNDS));
    let snapshot = v.get_view();
    let copy = v.clone();
    assert_eq!(copy.capacity(), 2);
    assert_eq!(v.set_at(0, a.clone()), Ok(()));
    assert!(Arc::ptr_eq(&v.get_at(0).unwrap(), &a));
    assert_eq!(copy.get_at(0), Ok(b.clone()));
    assert_eq!(snapshot.get_at(0), Ok(b.clone()));
    assert_eq!(v.remove_at(0), Ok(()));
    assert_eq!(v.get_at(0), Ok(a.clone()));
    v.replace_all([b.clone(), a.clone()]);
    assert_eq!(v.get_many(0, 100), Ok(vec![b, a.clone()]));
    v.remove_at_end();
    assert_eq!(v.size(), 1);
    v.replace_all([]);
    assert_eq!(v.capacity(), 0);
    for _ in 0..33 {
        v.append(a.clone());
    }
    assert_eq!(v.capacity(), 48);
    v.clear();
    assert_eq!(v.capacity(), 0);
    assert_eq!(v.size(), 0);
}

#[test]
fn views_and_iterators_have_snapshot_and_end_semantics() {
    // vector.c iterator_hstring_{get_Current,MoveNext,GetMany} 109–141 and view 252–310.
    // tests/speech.c 721 expects E_BOUNDS for Current at end.
    let a = Arc::new("a");
    let b = Arc::new("b");
    let mut vector = vector::Vector::from_items([a.clone(), b.clone()]);
    let view = vector.get_view();
    vector.clear();
    assert_eq!(view.size(), 2);
    assert_eq!(view.get_at(2), Err(E_BOUNDS));
    assert_eq!(view.index_of(&b), (true, 1));
    assert_eq!(view.index_of(&Arc::new("b")), (false, 0));
    assert_eq!(view.get_many(0, 0), Ok(vec![]));
    assert_eq!(view.get_many(0, 1), Ok(vec![a.clone()]));
    assert_eq!(view.get_many(1, usize::MAX), Ok(vec![b.clone()]));
    assert_eq!(view.get_many(2, 0), Err(E_BOUNDS));
    let mut iter = view.first();
    assert!(iter.has_current());
    assert_eq!(iter.current(), Ok(a.clone()));
    assert_eq!(iter.get_many(99), Ok(vec![a.clone(), b.clone()]));
    // GetMany delegates to the view without advancing index (vector.c 141).
    assert_eq!(iter.current(), Ok(a));
    assert!(iter.move_next());
    assert_eq!(iter.current(), Ok(b));
    assert!(!iter.move_next());
    assert!(!iter.move_next());
    assert!(!iter.has_current());
    assert_eq!(iter.current(), Err(E_BOUNDS));
    assert_eq!(iter.get_many(0), Err(E_BOUNDS));
    assert!(!vector.get_view().first().has_current());
}

#[test]
fn list_constraints_copy_commands_and_ignore_tags() {
    // listconstraint.c 121–136, 160–205, constraint_factory_CreateWithTag (calloc default).
    // tests/speech.c 1683, 1693–1696, 1725–1760.
    use list_constraint::ListConstraint;
    assert_eq!(ListConstraint::activate_instance(), E_NOTIMPL);
    assert_eq!(ListConstraint::create(None).err(), Some(E_POINTER));
    assert_eq!(
        ListConstraint::create_with_tag(None, Some("tag")).err(),
        Some(E_POINTER)
    );
    let commands: Vec<_> = ["hello", "world", "hello"]
        .into_iter()
        .map(|s| Arc::new(s.to_owned()))
        .collect();
    let mut c = ListConstraint::create_with_tag(Some(&commands), Some("ignored")).unwrap();
    assert!(!c.is_enabled());
    c.set_enabled(true);
    assert!(c.is_enabled());
    c.set_enabled(false);
    assert!(!c.is_enabled());
    let mut copy = c.commands();
    assert_eq!(copy.get_many(0, 10), Ok(commands.clone()));
    assert!(Arc::ptr_eq(&copy.get_at(0).unwrap(), &commands[0]));
    copy.clear();
    assert_eq!(c.commands().size(), 3);
    assert_eq!(c.tag(), E_NOTIMPL);
    assert_eq!(c.set_tag("replacement"), E_NOTIMPL);
    assert_eq!(c.constraint_type(), E_NOTIMPL);
    assert_eq!(c.probability(), E_NOTIMPL);
    assert_eq!(c.set_probability(-1), E_NOTIMPL);
    assert_eq!(
        ListConstraint::create(Some(&[])).unwrap().commands().size(),
        0
    );
}

#[test]
fn recognizer_session_and_compilation() {
    // recognizer.c session_StartAsync/StopAsync/PauseAsync/Resume (392–538), get_State 866–880.
    // tests/speech.c 1916, 1938, 1974, 1989, 2009, 2061–2065, 2082–2093.
    use recognizer::{finish_action, finish_compilation, Recognizer, RecognizerState as State};
    let mut r = Recognizer::default();
    assert_eq!(r.session.state(), State::Idle);
    assert!(!r.session.is_paused());
    let mut state = State::Processing;
    assert_eq!(r.get_state(None), E_POINTER);
    assert_eq!(r.get_state(Some(&mut state)), S_OK);
    assert_eq!(state, State::Idle);
    assert!(matches!(
        r.session.stop_async(),
        Err(COR_E_INVALIDOPERATION)
    ));
    let mut idle_pause = r.session.pause_async();
    finish_action(&mut idle_pause);
    assert_eq!(idle_pause.get_result(), Ok(None));
    assert_eq!(r.session.resume(), S_OK);
    assert_eq!(r.session.state(), State::Idle);
    let mut start = r.session.start_async().unwrap();
    assert_eq!(start.status(), (S_OK, AsyncStatus::Started));
    finish_action(&mut start);
    assert_eq!(start.status(), (S_OK, AsyncStatus::Completed));
    assert!(matches!(
        r.session.start_async(),
        Err(COR_E_INVALIDOPERATION)
    ));
    assert_eq!(r.session.state(), State::Capturing);
    let mut pause = r.session.pause_async();
    finish_action(&mut pause);
    assert_eq!(r.session.state(), State::Paused);
    assert!(r.session.is_paused());
    assert!(matches!(
        r.session.start_async(),
        Err(COR_E_INVALIDOPERATION)
    ));
    assert_eq!(r.session.resume(), S_OK);
    assert_eq!(r.session.state(), State::Capturing);
    assert!(!r.session.is_paused());
    r.session.pause_async();
    let mut stop = r.session.stop_async().unwrap();
    finish_action(&mut stop);
    assert_eq!(r.session.state(), State::Idle);
    assert!(!r.session.is_paused());
    assert!(matches!(
        r.session.stop_async(),
        Err(COR_E_INVALIDOPERATION)
    ));
    assert!(r.session.start_async().is_ok());
    assert_eq!(r.session.auto_stop_silence_timeout(), E_NOTIMPL);
    assert_eq!(r.session.set_auto_stop_silence_timeout(-1), E_NOTIMPL);
    assert_eq!(r.session.start_with_mode_async(-1), E_NOTIMPL);
    assert_eq!(r.session.cancel_async(), E_NOTIMPL);
    assert_eq!(r.close(), E_NOTIMPL);
    assert!(r.session.completed.is_empty());
    assert!(r.session.result_generated.is_empty());
    // tests/speech.c 1503: compilation result Success=0; recognizer ignores language/constraints.
    assert_eq!(r.constraints.size(), 0);
    r.constraints.append(Arc::new(
        list_constraint::ListConstraint::create(Some(&[])).unwrap(),
    ));
    let mut compilation = r.compile_constraints_async();
    assert_eq!(compilation.get_result(), Err(E_ILLEGAL_METHOD_CALL));
    finish_compilation(&mut compilation);
    assert_eq!(compilation.get_result(), Ok(Some(&0)));
    assert_eq!(
        Recognizer::new(Some("not-a-language")).session.state(),
        State::Idle
    );
    // recognizer.c recognizer_create: PCM, 16 kHz mono, 16-bit, half-second buffer.
    assert_eq!(
        recognizer::CAPTURE_FORMAT,
        recognizer::CaptureFormat {
            format_tag: 1,
            samples_per_second: 16_000,
            channels: 1,
            bits_per_sample: 16,
            block_align: 2,
            average_bytes_per_second: 32_000,
            buffer_duration: 5_000_000,
        }
    );
}

#[test]
fn synthesizer_options_defaults_and_unvalidated_setters() {
    // synthesizer.c synthesizer_options*_get/put_* store values without validation.
    // tests/speech.c 1219–1257: false metadata flags, doubles 1.0, silence Default=0.
    let mut s = synthesizer::Synthesizer::new("en-US", "English (United States)");
    assert_eq!(
        s.options,
        synthesizer::Options {
            include_word_boundary: false,
            include_sentence_boundary: false,
            audio_volume: 1.0,
            speaking_rate: 1.0,
            audio_pitch: 1.0,
            appended_silence: 0,
            punctuation_silence: 0,
        }
    );
    s.options.include_word_boundary = true;
    s.options.include_sentence_boundary = true;
    s.options.audio_volume = f64::NAN;
    s.options.speaking_rate = -1.0;
    s.options.audio_pitch = f64::INFINITY;
    s.options.appended_silence = -1;
    s.options.punctuation_silence = i32::MAX;
    assert!(s.options.include_word_boundary && s.options.include_sentence_boundary);
    assert!(s.options.audio_volume.is_nan());
    assert_eq!(s.options.speaking_rate, -1.0);
    assert_eq!(s.options.audio_pitch, f64::INFINITY);
    assert_eq!(s.options.appended_silence, -1);
    assert_eq!(s.options.punctuation_silence, i32::MAX);
    assert_eq!(s.close(), E_NOTIMPL); // synthesizer.c synthesizer_close_Close.
}

#[test]
fn voice_values_identity_lookup_and_selection() {
    // synthesizer.c voice_information_create 173–218, voice vector 341–405, dummy at 1771.
    // tests/speech.c 973–983 bounds/GetMany; 1059 put_Voice succeeds for an installed ID.
    use synthesizer::{Synthesizer, Voice, VoiceGender, Voices};
    let voices = Voices::new("fr-FR", "français (France)");
    assert_eq!(voices.size(), 1);
    let voice = voices.get_at(0).unwrap();
    assert_eq!(voice.id, "--void--");
    assert_eq!(voice.display_name, "Dummy voice");
    assert_eq!(voice.language, "fr-FR");
    assert_eq!(voice.description, "Dummy voice - français (France)");
    assert_eq!(voice.gender, VoiceGender::Male);
    assert_eq!(voices.get_at(1), Err(E_BOUNDS));
    assert_eq!(voices.get_at(usize::MAX), Err(E_BOUNDS));
    assert_eq!(voices.get_many(0, 0), vec![]);
    assert_eq!(voices.get_many(1, 10), vec![]);
    assert_eq!(voices.get_many(0, 10), vec![voice.clone()]);
    assert!(Arc::ptr_eq(&voices.get_many(0, 1)[0], &voice));
    let mut index = 123;
    assert!(voices.index_of(&voice, &mut index));
    assert_eq!(index, 0);
    let default = voices.default_voice();
    assert_eq!(default, voice);
    assert!(!Arc::ptr_eq(&default, &voice));
    index = 123;
    assert!(!voices.index_of(&default, &mut index));
    assert_eq!(index, 123);
    let mut synth = Synthesizer::new("fr-FR", "français (France)");
    assert_eq!(synth.voice(), default);
    assert_eq!(synth.set_voice(voice.clone()), S_OK);
    assert!(Arc::ptr_eq(&synth.voice(), &voice));
    let invalid = Arc::new(Voice::new(
        "Other",
        "--VOID--",
        "en-US",
        "English",
        VoiceGender::Female,
    ));
    assert_eq!(synth.set_voice(invalid), E_BOUNDS);
    assert!(Arc::ptr_eq(&synth.voice(), &voice));
    // put_Voice compares only IDs and retains the supplied object, not the cached voice.
    let same_id = Arc::new(Voice::new(
        "Custom",
        "--void--",
        "",
        "",
        VoiceGender::Female,
    ));
    assert_eq!(synth.set_voice(same_id.clone()), S_OK);
    assert!(Arc::ptr_eq(&synth.voice(), &same_id));
}

#[test]
fn synthesis_ignores_input_and_returns_empty_stream() {
    // tests/speech.c 1168–1187: NULL and invalid SSML accepted; 1089: stream size.
    // synthesizer.c synthesis_stream_random_access_* 592–661, synthesizer_Synthesize*.
    let synth = synthesizer::Synthesizer::new("en-US", "English (United States)");
    for input in [None, Some(""), Some("hello"), Some("not XML\0🗣")] {
        for mut op in [synth.synthesize_text(input), synth.synthesize_ssml(input)] {
            assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
            synthesizer::finish_synthesis(&mut op);
            let stream = op.get_result().unwrap().unwrap();
            assert_eq!(stream.size(), 0);
            assert_eq!(stream.position(), (E_NOTIMPL, 0));
            assert_eq!(stream.can_read(), (E_NOTIMPL, false));
            assert_eq!(stream.can_write(), (E_NOTIMPL, false));
            assert_eq!(stream.set_size(u64::MAX), E_NOTIMPL);
            assert_eq!(stream.seek(1), E_NOTIMPL);
            assert_eq!(stream.input_stream_at(0), E_NOTIMPL);
            assert_eq!(stream.output_stream_at(0), E_NOTIMPL);
            assert_eq!(stream.clone_stream(), E_NOTIMPL);
            assert_eq!(stream.markers().size(), 0);
            assert_eq!(stream.markers().get_at(0), Err(E_BOUNDS));
        }
    }
}

#[test]
fn stream_reads_return_original_buffer_even_after_close() {
    // synthesizer.c async_operation_with_progress_buffer_uint32_create checks buffer;
    // async_info_* 839–876 are constant stubs; tests/speech.c 1111–1114 check status/identity.
    let stream = synthesizer::SynthesisStream;
    assert!(matches!(
        stream.read_async::<Vec<u8>>(None, 0, 0),
        Err(E_POINTER)
    ));
    let buffer = Arc::new(vec![1, 2, 3]);
    let op = stream
        .read_async(Some(buffer.clone()), u32::MAX, u32::MAX)
        .unwrap();
    assert!(Arc::ptr_eq(&op.result(), &buffer));
    assert_eq!(*op.result(), [1, 2, 3]);
    assert_eq!(op.id(), 1);
    assert_eq!(op.status(), AsyncStatus::Completed);
    assert_eq!(op.error_code(), S_OK);
    assert_eq!(op.put_progress(), E_NOTIMPL);
    assert_eq!(op.get_progress(), E_NOTIMPL);
    assert_eq!(op.put_completed(), E_NOTIMPL);
    assert_eq!(op.get_completed(), E_NOTIMPL);
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.status(), AsyncStatus::Completed);
    assert!(Arc::ptr_eq(&op.result(), &buffer));
}
