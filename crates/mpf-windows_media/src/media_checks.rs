//! The two tests of Wine's `dlls/windows.media/tests/media.c`, replayed against the port.
//!
//! `RoGetActivationFactory` and `RoActivateInstance` live in combase
//! (`dlls/combase/roapi.c`); their reference traffic is reproduced by the helpers below:
//! `DllGetActivationFactory` (+1), `IActivationFactory_QueryInterface(iid)` (+1), then
//! `IActivationFactory_Release` of the first pointer (-1). `RoActivateInstance` does that
//! with `IID_IActivationFactory`, calls `ActivateInstance`, and releases the factory.

use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `check_interface` from `media.c`: `S_OK` if supported, else `E_NOINTERFACE`; a successful
/// query is released at once.
fn check_captions_interface(statics: &mut CaptionsStatics, iid: &Guid, supported: bool) {
    match statics.query_interface(iid) {
        Ok(_) => {
            assert!(supported);
            statics.release();
        }
        Err(hr) => {
            assert!(!supported);
            assert_eq!(hr, E_NOINTERFACE);
        }
    }
}

fn check_factory_interface(statics: &mut MediaTranscoderStatics, iid: &Guid, supported: bool) {
    match statics.query_interface(iid) {
        Ok(_) => {
            assert!(supported);
            statics.release();
        }
        Err(hr) => {
            assert!(!supported);
            assert_eq!(hr, E_NOINTERFACE);
        }
    }
}

fn check_transcoder_interface(transcoder: &mut MediaTranscoder, iid: &Guid, supported: bool) {
    match transcoder.query_interface(iid) {
        Ok(_) => {
            assert!(supported);
            transcoder.release();
        }
        Err(hr) => {
            assert!(!supported);
            assert_eq!(hr, E_NOINTERFACE);
        }
    }
}

/// `RoGetActivationFactory(str, &IID_IActivationFactory, ...)` against this DLL.
fn ro_get_activation_factory(dll: &mut WindowsMedia, name: &str) -> ActivationClass {
    let class = dll_get_activation_factory(dll, &wide(name)).unwrap();
    match class {
        ActivationClass::ClosedCaptionProperties => {
            let iface = dll.captions.query_interface(&IID_IACTIVATIONFACTORY);
            assert_eq!(iface, Ok(Interface::ActivationFactory));
            dll.captions.release();
        }
        ActivationClass::MediaTranscoder => {
            let iface = dll.transcoder.query_interface(&IID_IACTIVATIONFACTORY);
            assert_eq!(iface, Ok(Interface::ActivationFactory));
            dll.transcoder.release();
        }
    }
    class
}

/// `test_CaptionStatics`.
#[test]
fn test_caption_statics() {
    let mut dll = WindowsMedia::default();
    // `hr = RoGetActivationFactory( str, &IID_IActivationFactory, ... ); ok( hr == S_OK ...`
    assert_eq!(
        ro_get_activation_factory(
            &mut dll,
            "Windows.Media.ClosedCaptioning.ClosedCaptionProperties"
        ),
        ActivationClass::ClosedCaptionProperties
    );
    let factory = &mut dll.captions;

    // `check_interface( factory, &IID_IUnknown, TRUE )`, IInspectable TRUE, IAgileObject FALSE.
    check_captions_interface(factory, &IID_IUNKNOWN, true);
    check_captions_interface(factory, &IID_IINSPECTABLE, true);
    check_captions_interface(factory, &IID_IAGILEOBJECT, false);

    // `IActivationFactory_QueryInterface( factory, &IID_IClosedCaptionPropertiesStatics, ...)`
    // `ok( hr == S_OK ...`
    assert_eq!(
        factory.query_interface(&IID_ICLOSEDCAPTIONPROPERTIESSTATICS),
        Ok(Interface::ClosedCaptionPropertiesStatics)
    );

    // `ok( color == ClosedCaptionColor_Default ...` and the other `*_Default` checks.
    assert_eq!(factory.font_color(), Ok(ClosedCaptionColor::Default));
    assert_eq!(factory.font_opacity(), Ok(ClosedCaptionOpacity::Default));
    assert_eq!(factory.font_size(), Ok(ClosedCaptionSize::Default));
    assert_eq!(factory.font_style(), Ok(ClosedCaptionStyle::Default));
    assert_eq!(factory.font_effect(), Ok(ClosedCaptionEdgeEffect::Default));
    assert_eq!(factory.background_color(), Ok(ClosedCaptionColor::Default));
    assert_eq!(
        factory.background_opacity(),
        Ok(ClosedCaptionOpacity::Default)
    );
    assert_eq!(factory.region_color(), Ok(ClosedCaptionColor::Default));
    assert_eq!(factory.region_opacity(), Ok(ClosedCaptionOpacity::Default));

    // `todo_wine ok( hr == E_INVALIDARG, "get_Computed*Color ...` : Wine returns the
    // `E_NOTIMPL` of the `captions_get_Computed*Color` stubs.
    assert_eq!(factory.computed_font_color(), Err(E_NOTIMPL));
    assert_eq!(factory.computed_background_color(), Err(E_NOTIMPL));
    assert_eq!(factory.computed_region_color(), Err(E_NOTIMPL));

    // `ref = IClosedCaptionPropertiesStatics_Release( caption_statics ); ok( ref == 2 ...`
    assert_eq!(factory.release(), 2);
    // `ref = IActivationFactory_Release( factory ); ok( ref == 1 ...`
    assert_eq!(factory.release(), 1);
}

/// `test_MediaTranscoderStatics`.
#[test]
fn test_media_transcoder_statics() {
    let name = "Windows.Media.Transcoding.MediaTranscoder";
    let mut dll = WindowsMedia::default();
    assert_eq!(
        ro_get_activation_factory(&mut dll, name),
        ActivationClass::MediaTranscoder
    );

    // IUnknown TRUE, IInspectable TRUE, IAgileObject FALSE, IMediaTranscoder FALSE.
    check_factory_interface(&mut dll.transcoder, &IID_IUNKNOWN, true);
    check_factory_interface(&mut dll.transcoder, &IID_IINSPECTABLE, true);
    check_factory_interface(&mut dll.transcoder, &IID_IAGILEOBJECT, false);
    check_factory_interface(&mut dll.transcoder, &IID_IMEDIATRANSCODER, false);

    // `hr = RoActivateInstance( str, &inspectable ); ok( hr == S_OK ...`
    ro_get_activation_factory(&mut dll, name);
    let mut inspectable = dll.transcoder.activate_instance().unwrap();
    dll.transcoder.release();

    // `IInspectable_QueryInterface( inspectable, &IID_IMediaTranscoder, ...); ok( hr == S_OK ...`
    assert_eq!(
        inspectable.query_interface(&IID_IMEDIATRANSCODER),
        Ok(Interface::MediaTranscoder)
    );
    // `check_interface( media_transcoder, &IID_IAgileObject, TRUE )`
    check_transcoder_interface(&mut inspectable, &IID_IAGILEOBJECT, true);
    check_transcoder_interface(
        &mut inspectable,
        &IID_ICLOSEDCAPTIONPROPERTIESSTATICS,
        false,
    );

    // `ref = IMediaTranscoder_Release( media_transcoder ); ok( ref == 1 ...`
    assert_eq!(inspectable.release(), 1);
    // `ref = IInspectable_Release( inspectable ); ok( ref == 0 ...`
    assert_eq!(inspectable.release(), 0);
    // `ref = IActivationFactory_Release( factory ); ok( ref == 1 ...`
    assert_eq!(dll.transcoder.release(), 1);
}
