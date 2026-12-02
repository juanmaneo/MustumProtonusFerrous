//! Factory dispatch from Wine main.c; these tests do not claim COM object activation.
use mpf_amstream::class_factory::{dll_get_class_object, ComError, ObjectKind};
use mpf_amstream::*;

#[test]
fn factory_checks_interface_before_class() {
    assert_eq!(
        dll_get_class_object(&Guid::default(), &Guid::default()),
        Err(ComError::NoInterface)
    );
    assert_eq!(
        dll_get_class_object(&Guid::default(), &IID_IUNKNOWN),
        Err(ComError::ClassNotAvailable)
    );
    // Defined in amstream.idl, but absent from main.c's creation table.
    let media_type_stream = Guid {
        data1: 0xcf0f2f7c,
        data2: 0xf7bf,
        data3: 0x11d0,
        data4: [0x90, 0x0d, 0, 0xc0, 0x4f, 0xd9, 0x18, 0x9d],
    };
    assert_eq!(
        dll_get_class_object(&media_type_stream, &IID_ICLASSFACTORY),
        Err(ComError::ClassNotAvailable)
    );
}

#[test]
fn all_five_creation_targets_reject_aggregation() {
    let cases = [
        (CLSID_AMMULTIMEDIASTREAM, ObjectKind::MultiMediaStream),
        (CLSID_AMDIRECTDRAWSTREAM, ObjectKind::DirectDrawStream),
        (CLSID_AMAUDIOSTREAM, ObjectKind::AudioStream),
        (CLSID_AMAUDIODATA, ObjectKind::AudioData),
        (CLSID_MEDIASTREAMFILTER, ObjectKind::MediaStreamFilter),
    ];
    for (clsid, kind) in cases {
        assert_eq!(kind.clsid(), clsid);
        for iid in [IID_IUNKNOWN, IID_ICLASSFACTORY] {
            let factory = dll_get_class_object(&clsid, &iid).expect("factory");
            assert_eq!(factory.kind(), kind);
            assert_eq!(factory.creation_target(false), Ok(kind));
            assert_eq!(factory.creation_target(true), Err(ComError::NoAggregation));
            assert_eq!(factory.query_interface(&iid), Ok(()));
            assert_eq!(
                factory.query_interface(&Guid::default()),
                Err(ComError::NoInterface)
            );
        }
    }
}

#[test]
fn typed_errors_preserve_hresult_codes() {
    assert_eq!(ComError::NoInterface.hresult(), 0x80004002);
    assert_eq!(ComError::ClassNotAvailable.hresult(), 0x80040111);
    assert_eq!(ComError::NoAggregation.hresult(), 0x80040110);
}
