//! Boundary and branch checks for the ported logic. Expectations follow the C source of
//! `dlls/windows.media/{main,captions,transcoder}.c`, the IDL files in `include/`, and
//! `libs/winecrt0/dll_canunload.c`, as cited per test.

use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `windows.media.spec` exports, and `dll_canunload.c`'s `return S_FALSE;`.
#[test]
fn dll_can_unload_now_is_s_false() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert!(!failed(dll_can_unload_now()));
}

/// `main.c`: `DllGetClassObject` returns `CLASS_E_CLASSNOTAVAILABLE`.
#[test]
fn dll_get_class_object_is_unavailable() {
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x8004_0111);
    assert!(failed(dll_get_class_object()));
}

/// `failed` is `FAILED`: a sign test on the 32-bit pattern.
#[test]
fn failed_is_a_sign_test() {
    assert!(!failed(S_OK));
    assert!(!failed(S_FALSE));
    assert!(failed(E_NOTIMPL));
    assert!(failed(E_NOINTERFACE));
    assert_eq!(E_NOTIMPL as u32, 0x8000_4001);
    assert_eq!(E_NOINTERFACE as u32, 0x8000_4002);
}

/// `main.c`: each match adds one reference to its own static factory only.
#[test]
fn activation_factory_lookup_refs_matching_factory() {
    let mut dll = WindowsMedia::default();
    assert_eq!(
        dll_get_activation_factory(&mut dll, &wide(RUNTIME_CLASS_CLOSED_CAPTION_PROPERTIES)),
        Ok(ActivationClass::ClosedCaptionProperties)
    );
    assert_eq!(
        (dll.captions.ref_count(), dll.transcoder.ref_count()),
        (2, 1)
    );
    assert_eq!(
        dll_get_activation_factory(&mut dll, &wide(RUNTIME_CLASS_MEDIA_TRANSCODER)),
        Ok(ActivationClass::MediaTranscoder)
    );
    assert_eq!(
        (dll.captions.ref_count(), dll.transcoder.ref_count()),
        (2, 2)
    );
}

/// `main.c` uses `wcscmp`: the name ends at the first NUL, and the NULL HSTRING is `L""`.
#[test]
fn activation_factory_lookup_uses_wcscmp() {
    let mut dll = WindowsMedia::default();
    let mut with_nul = wide(RUNTIME_CLASS_MEDIA_TRANSCODER);
    with_nul.extend([0, u16::from(b'X')]);
    assert_eq!(
        dll_get_activation_factory(&mut dll, &with_nul),
        Ok(ActivationClass::MediaTranscoder)
    );

    for bad in [
        String::new(),
        "\0".to_string(),
        "windows.media.transcoding.mediatranscoder".to_string(),
        "Windows.Media.Transcoding.MediaTranscoder ".to_string(),
        "Windows.Media.Transcoding.MediaTranscode".to_string(),
        "Windows.Media.Transcoding\0.MediaTranscoder".to_string(),
        "Windows.Media.ClosedCaptioning".to_string(),
    ] {
        assert_eq!(
            dll_get_activation_factory(&mut dll, &wide(&bad)),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{bad:?}"
        );
    }
    assert_eq!(
        (dll.captions.ref_count(), dll.transcoder.ref_count()),
        (1, 2)
    );
}

/// `captions.c`: base IIDs from either face give the factory face; a near-miss IID and the
/// IIDs the object does not list give `E_NOINTERFACE` without a reference.
#[test]
fn captions_query_interface_table() {
    let mut s = CaptionsStatics::default();
    assert_eq!(s.ref_count(), 1);
    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_IACTIVATIONFACTORY] {
        assert_eq!(s.query_interface(&iid), Ok(Interface::ActivationFactory));
    }
    assert_eq!(s.ref_count(), 4);
    let near = Guid {
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x47],
        ..IID_IUNKNOWN
    };
    for iid in [near, IID_IAGILEOBJECT, IID_IMEDIATRANSCODER] {
        assert_eq!(s.query_interface(&iid), Err(E_NOINTERFACE));
    }
    assert_eq!(s.ref_count(), 4);
}

/// `captions.c`: the `FIXME ... stub!` methods return `E_NOTIMPL`.
#[test]
fn captions_stubs_are_not_implemented() {
    let s = CaptionsStatics::default();
    assert_eq!(s.get_iids(), E_NOTIMPL);
    assert_eq!(s.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(s.get_trust_level(), E_NOTIMPL);
    assert_eq!(s.activate_instance(), E_NOTIMPL);
    assert_eq!(s, CaptionsStatics::default());
}

/// `captions.c` has no free on Release, and `InterlockedIncrement`/`Decrement` wrap.
#[test]
fn captions_ref_count_wraps() {
    let mut s = CaptionsStatics::default();
    assert_eq!(s.release(), 0);
    assert_eq!(s.release(), u32::MAX);
    assert_eq!(s.add_ref(), 0);
    s.ref_count = i32::MAX;
    assert_eq!(s.add_ref(), 0x8000_0000);
    assert_eq!(s.ref_count(), i32::MIN);
}

/// `windows.media.closedcaptioning.idl` discriminants, and `*_Default` as the default.
#[test]
fn caption_enum_values_match_idl() {
    use ClosedCaptionColor as C;
    let colors = [
        C::Default,
        C::White,
        C::Black,
        C::Red,
        C::Green,
        C::Blue,
        C::Yellow,
        C::Magenta,
        C::Cyan,
    ];
    for (i, c) in colors.into_iter().enumerate() {
        assert_eq!(c as usize, i);
    }
    use ClosedCaptionEdgeEffect as E;
    let effects = [
        E::Default,
        E::None,
        E::Raised,
        E::Depressed,
        E::Uniform,
        E::DropShadow,
    ];
    for (i, e) in effects.into_iter().enumerate() {
        assert_eq!(e as usize, i);
    }
    use ClosedCaptionOpacity as O;
    let opacities = [
        O::Default,
        O::OneHundredPercent,
        O::SeventyFivePercent,
        O::TwentyFivePercent,
        O::ZeroPercent,
    ];
    for (i, o) in opacities.into_iter().enumerate() {
        assert_eq!(o as usize, i);
    }
    use ClosedCaptionSize as Z;
    let sizes = [
        Z::Default,
        Z::FiftyPercent,
        Z::OneHundredPercent,
        Z::OneHundredFiftyPercent,
        Z::TwoHundredPercent,
    ];
    for (i, z) in sizes.into_iter().enumerate() {
        assert_eq!(z as usize, i);
    }
    use ClosedCaptionStyle as S;
    let styles = [
        S::Default,
        S::MonospacedWithSerifs,
        S::ProportionalWithSerifs,
        S::MonospacedWithoutSerifs,
        S::ProportionalWithoutSerifs,
        S::Casual,
        S::Cursive,
        S::SmallCapitals,
    ];
    for (i, s) in styles.into_iter().enumerate() {
        assert_eq!(s as usize, i);
    }
    assert_eq!(C::default(), C::Default);
    assert_eq!(E::default(), E::Default);
    assert_eq!(O::default(), O::Default);
    assert_eq!(Z::default(), Z::Default);
    assert_eq!(S::default(), S::Default);
    assert_eq!(
        Color::default(),
        Color {
            a: 0,
            r: 0,
            g: 0,
            b: 0
        }
    );
}

/// `captions.c`: the getters do not change the reference count.
#[test]
fn caption_getters_leave_state_alone() {
    let s = CaptionsStatics::default();
    let _ = (s.font_color(), s.computed_font_color(), s.region_opacity());
    assert_eq!(s.ref_count(), 1);
}

/// `transcoder.c` `factory_QueryInterface`: `IAgileObject`, `IMediaTranscoder` and the
/// captions statics IID are rejected without a reference.
#[test]
fn transcoder_factory_query_interface_table() {
    let mut f = MediaTranscoderStatics::default();
    assert_eq!(f.ref_count(), 1);
    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_IACTIVATIONFACTORY] {
        assert_eq!(f.query_interface(&iid), Ok(Interface::ActivationFactory));
    }
    assert_eq!(f.ref_count(), 4);
    for iid in [
        IID_IAGILEOBJECT,
        IID_IMEDIATRANSCODER,
        IID_ICLOSEDCAPTIONPROPERTIESSTATICS,
    ] {
        assert_eq!(f.query_interface(&iid), Err(E_NOINTERFACE));
    }
    assert_eq!(f.ref_count(), 4);
}

/// `transcoder.c` factory stubs, and `ActivateInstance` (`impl->ref = 1`) leaving the
/// factory count alone.
#[test]
fn transcoder_factory_stubs_and_activation() {
    let mut f = MediaTranscoderStatics::default();
    assert_eq!(f.get_iids(), E_NOTIMPL);
    assert_eq!(f.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(f.get_trust_level(), E_NOTIMPL);
    let a = f.activate_instance().unwrap();
    let b = f.activate_instance().unwrap();
    assert_eq!((a.ref_count(), b.ref_count(), f.ref_count()), (1, 1, 1));
    assert_eq!(f.release(), 0);
    assert_eq!(f.release(), u32::MAX);
    assert_eq!(f.add_ref(), 0);
}

/// `media_transcoder_QueryInterface`: four IIDs answer, the factory IIDs do not.
#[test]
fn transcoder_query_interface_table() {
    let mut t = MediaTranscoderStatics::default()
        .activate_instance()
        .unwrap();
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IMEDIATRANSCODER,
    ] {
        assert_eq!(t.query_interface(&iid), Ok(Interface::MediaTranscoder));
    }
    assert_eq!(t.ref_count(), 5);
    for iid in [IID_IACTIVATIONFACTORY, IID_ICLOSEDCAPTIONPROPERTIESSTATICS] {
        assert_eq!(t.query_interface(&iid), Err(E_NOINTERFACE));
    }
    assert_eq!(t.ref_count(), 5);
    assert_eq!(t.add_ref(), 6);
    assert_eq!(t.release(), 5);
}

/// `transcoder.c`: every `IMediaTranscoder` method is a `FIXME ... stub!` returning
/// `E_NOTIMPL`, so a put is never visible through the matching get.
#[test]
fn transcoder_methods_are_stubs() {
    let mut t = MediaTranscoderStatics::default()
        .activate_instance()
        .unwrap();
    let id = wide("Windows.Media.VideoEffects.VideoStabilization");
    assert_eq!(t.get_iids(), E_NOTIMPL);
    assert_eq!(t.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(t.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        t.put_trim_start_time(TimeSpan { duration: i64::MAX }),
        E_NOTIMPL
    );
    assert_eq!(t.trim_start_time(), Err(E_NOTIMPL));
    assert_eq!(t.put_trim_stop_time(TimeSpan { duration: -1 }), E_NOTIMPL);
    assert_eq!(t.trim_stop_time(), Err(E_NOTIMPL));
    assert_eq!(t.put_always_reencode(true), E_NOTIMPL);
    assert_eq!(t.always_reencode(), Err(E_NOTIMPL));
    assert_eq!(t.put_hardware_acceleration_enabled(false), E_NOTIMPL);
    assert_eq!(t.hardware_acceleration_enabled(), Err(E_NOTIMPL));
    assert_eq!(t.add_audio_effect(&id), E_NOTIMPL);
    assert_eq!(t.add_audio_effect_with_settings(&[], true), E_NOTIMPL);
    assert_eq!(t.add_video_effect(&id), E_NOTIMPL);
    assert_eq!(t.add_video_effect_with_settings(&id, false), E_NOTIMPL);
    assert_eq!(t.clear_effects(), E_NOTIMPL);
    assert_eq!(t.prepare_file_transcode_async(), E_NOTIMPL);
    assert_eq!(t.prepare_stream_transcode_async(), E_NOTIMPL);
    assert_eq!(t.ref_count(), 1);
    assert_eq!(TimeSpan::default(), TimeSpan { duration: 0 });
}

/// The IIDs are distinct, as each `IsEqualGUID` branch relies on.
#[test]
fn iids_are_distinct() {
    let all = [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
        IID_ICLOSEDCAPTIONPROPERTIESSTATICS,
        IID_IMEDIATRANSCODER,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }
}
