use mpf_windows_graphics::{
    activation_factory_for_runtime_class, ActivationFactory, RUNTIME_CLASS_DISPLAY_INFORMATION,
};

#[test]
fn wine_display_information_factory_is_available() {
    // Wine's dlls/windows.graphics/tests/graphics.c requests this runtime class's activation
    // factory and checks the IDisplayInformationStatics interface.
    assert_eq!(
        activation_factory_for_runtime_class(RUNTIME_CLASS_DISPLAY_INFORMATION),
        Some(ActivationFactory::DisplayInformation)
    );
    assert_eq!(
        ActivationFactory::DisplayInformation.runtime_class_name(),
        "Windows.Graphics.Display.DisplayInformation"
    );
}

#[test]
fn only_the_exact_runtime_class_name_is_supported() {
    // Wine's DllGetActivationFactory compares against the class name with wcscmp.
    for unsupported in [
        "",
        "Windows.Graphics.Display.Other",
        "Windows.Graphics.Display.DisplayInformationExtra",
        "windows.graphics.display.displayinformation",
        "Windows.Graphics.Display.DisplayInformation ",
    ] {
        assert_eq!(
            activation_factory_for_runtime_class(unsupported),
            None,
            "unexpected factory for {unsupported:?}"
        );
    }
}
