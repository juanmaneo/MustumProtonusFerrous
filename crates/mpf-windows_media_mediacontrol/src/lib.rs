//! Portable activation and factory-interface behavior from Wine
//! `dlls/windows.media.mediacontrol`.
//!
//! This models `DllGetActivationFactory` and the factory's `QueryInterface` contract; it does not
//! implement COM vtables, reference counting, or the media-control runtime methods.

pub const MODULE: &str = "windows.media.mediacontrol.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 11;
pub const STUB_DECLARATIONS: usize = 8;
pub const BUILD_INPUTS: usize = 2;

pub type HResult = u32;

pub const S_OK: HResult = 0x0000_0000;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

/// The one runtime class declared in Wine's `classes.idl`.
pub const SYSTEM_MEDIA_TRANSPORT_CONTROLS_RUNTIME_CLASS: &str =
    "Windows.Media.SystemMediaTransportControls";

/// IID from `systemmediatransportcontrolsinterop.idl`.
pub const SYSTEM_MEDIA_TRANSPORT_CONTROLS_INTEROP_IID: &str =
    "ddb0472d-c911-4a1f-86d9-dc3d71a95f5a";

/// The statics factory returned for the supported runtime class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActivationFactory;

/// An interface identifier accepted by the statics factory's `QueryInterface`.
///
/// `Other` represents any IID not explicitly handled by Wine. The four base interfaces are served
/// by the factory's `IActivationFactory` interface pointer; the interop interface is a separate
/// pointer on the same factory object.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactoryInterface {
    Unknown,
    Inspectable,
    AgileObject,
    ActivationFactory,
    SystemMediaTransportControlsInterop,
    Other,
}

impl ActivationFactory {
    /// Models the interfaces accepted by Wine's `factory_QueryInterface`.
    ///
    /// Wine returns `E_NOINTERFACE` and a null output interface for any unsupported IID.
    pub const fn query_interface(
        self,
        interface: FactoryInterface,
    ) -> Result<FactoryInterface, HResult> {
        match interface {
            FactoryInterface::Unknown
            | FactoryInterface::Inspectable
            | FactoryInterface::AgileObject
            | FactoryInterface::ActivationFactory
            | FactoryInterface::SystemMediaTransportControlsInterop => Ok(interface),
            FactoryInterface::Other => Err(E_NOINTERFACE),
        }
    }
}

/// Resolves a runtime class to Wine's media-control statics factory.
///
/// Wine compares the `WindowsGetStringRawBuffer` result with `wcscmp`, so class matching is
/// case-sensitive and terminates at the first NUL code unit. Rust strings are UTF-8 here; a NUL
/// character is treated as that terminator to preserve this behavior.
#[must_use]
pub fn dll_get_activation_factory(class_id: &str) -> Result<ActivationFactory, HResult> {
    let class_id = class_id.split('\0').next().unwrap_or_default();
    if class_id == SYSTEM_MEDIA_TRANSPORT_CONTROLS_RUNTIME_CLASS {
        Ok(ActivationFactory)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_factory_matches_only_the_declared_runtime_class() {
        assert_eq!(
            dll_get_activation_factory(SYSTEM_MEDIA_TRANSPORT_CONTROLS_RUNTIME_CLASS),
            Ok(ActivationFactory)
        );
        assert_eq!(
            dll_get_activation_factory("Windows.Media.SystemMediaTransportControlsExtra"),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory("windows.media.SystemMediaTransportControls"),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory("Windows.Media.SystemMediaTransportControls "),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory(""),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }

    #[test]
    fn activation_factory_uses_wine_wcscmp_string_termination() {
        assert_eq!(
            dll_get_activation_factory(
                "Windows.Media.SystemMediaTransportControls\0ignored suffix"
            ),
            Ok(ActivationFactory)
        );
    }

    #[test]
    fn factory_query_interface_accepts_wine_supported_interfaces() {
        let factory = dll_get_activation_factory(SYSTEM_MEDIA_TRANSPORT_CONTROLS_RUNTIME_CLASS)
            .expect("Wine exports a factory for the declared runtime class");

        for interface in [
            FactoryInterface::Unknown,
            FactoryInterface::Inspectable,
            FactoryInterface::AgileObject,
            FactoryInterface::ActivationFactory,
            FactoryInterface::SystemMediaTransportControlsInterop,
        ] {
            assert_eq!(factory.query_interface(interface), Ok(interface));
        }

        assert_eq!(
            factory.query_interface(FactoryInterface::Other),
            Err(E_NOINTERFACE)
        );
    }

    #[test]
    fn reference_build_contract() {
        assert_eq!(MODULE, "windows.media.mediacontrol.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (11, 8, 2)
        );
        assert_eq!(
            SYSTEM_MEDIA_TRANSPORT_CONTROLS_INTEROP_IID,
            "ddb0472d-c911-4a1f-86d9-dc3d71a95f5a"
        );
    }
}
