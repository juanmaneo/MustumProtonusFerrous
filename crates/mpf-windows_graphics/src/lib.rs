//! Portable activation-factory lookup from Wine's `dlls/windows.graphics/main.c`.
//!
//! Wine exposes the `DisplayInformation` statics factory. COM interfaces and the statics
//! implementation itself are not modeled.
pub const MODULE: &str = "windows.graphics.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// Runtime class handled by Wine's `DllGetActivationFactory` implementation.
pub const RUNTIME_CLASS_DISPLAY_INFORMATION: &str = "Windows.Graphics.Display.DisplayInformation";

/// An activation factory exposed by `windows.graphics.dll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActivationFactory {
    DisplayInformation,
}

impl ActivationFactory {
    /// The runtime class name that selects this factory.
    pub const fn runtime_class_name(self) -> &'static str {
        match self {
            Self::DisplayInformation => RUNTIME_CLASS_DISPLAY_INFORMATION,
        }
    }
}

/// Looks up a WinRT activation factory by its exact runtime-class name.
///
/// Wine compares the requested name with `wcscmp`, so matching is case-sensitive.
pub fn activation_factory_for_runtime_class(class_name: &str) -> Option<ActivationFactory> {
    (class_name == RUNTIME_CLASS_DISPLAY_INFORMATION)
        .then_some(ActivationFactory::DisplayInformation)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.graphics.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
