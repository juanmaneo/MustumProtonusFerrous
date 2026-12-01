use mpf_windows_perception_stub::{
    dll_get_activation_factory, ActivationFactory, BUILD_INPUTS, CLASS_E_CLASSNOTAVAILABLE,
    EXPORT_DECLARATIONS, IMPORTS, MODULE, STUB_DECLARATIONS,
};

#[test]
fn reference_contract() {
    assert_eq!(MODULE, "windows.perception.stub.dll");
    assert_eq!(IMPORTS, "combase user32");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (5, 2, 7)
    );
}

#[test]
fn activation_factory_dispatch_matches_reference_runtime_classes() {
    let cases = [
        (
            "Windows.Perception.Spatial.Surfaces.SpatialSurfaceObserver",
            ActivationFactory::SpatialSurfaceObserver,
        ),
        (
            "Windows.Graphics.Holographic.HolographicSpace",
            ActivationFactory::HolographicSpace,
        ),
        (
            "Windows.Perception.Spatial.SpatialAnchorExporter",
            ActivationFactory::SpatialAnchorExporter,
        ),
    ];

    for (runtime_class, expected_factory) in cases {
        let class_id: Vec<_> = runtime_class.encode_utf16().collect();
        assert_eq!(dll_get_activation_factory(&class_id), Ok(expected_factory));
        assert_eq!(expected_factory.runtime_class_name(), runtime_class);
    }
}

#[test]
fn activation_factory_dispatch_uses_wcscmp_class_id_semantics() {
    let mut terminated: Vec<_> = ActivationFactory::HolographicSpace
        .runtime_class_name()
        .encode_utf16()
        .collect();
    terminated.push(0);
    terminated.extend("ignored".encode_utf16());

    assert_eq!(
        dll_get_activation_factory(&terminated),
        Ok(ActivationFactory::HolographicSpace)
    );
    assert_eq!(
        dll_get_activation_factory(&[]),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );

    let wrong_case: Vec<_> = "windows.graphics.holographic.holographicspace"
        .encode_utf16()
        .collect();
    assert_eq!(
        dll_get_activation_factory(&wrong_case),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
}
