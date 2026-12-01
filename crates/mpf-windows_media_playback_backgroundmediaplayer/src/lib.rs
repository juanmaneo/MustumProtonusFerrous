//! Deterministic public-contract model for Wine's
//! `dlls/windows.media.playback.backgroundmediaplayer`.
//!
//! This describes export lookup and the behavior evidenced by Wine's
//! `windows.media.playback.backgroundmediaplayer.spec`, `main.c`, and
//! `tests/playback.c`; it is not a WinRT implementation.

pub const MODULE: &str = "windows.media.playback.backgroundmediaplayer.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// The three exports declared by Wine's module `.spec`.
pub const EXPORTS: [&str; EXPORT_DECLARATIONS] = [
    "DllCanUnloadNow",
    "DllGetActivationFactory",
    "DllGetClassObject",
];

/// An export declared by the Wine module spec.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Export {
    DllCanUnloadNow,
    DllGetActivationFactory,
    DllGetClassObject,
}

impl Export {
    pub const fn name(self) -> &'static str {
        match self {
            Self::DllCanUnloadNow => "DllCanUnloadNow",
            Self::DllGetActivationFactory => "DllGetActivationFactory",
            Self::DllGetClassObject => "DllGetClassObject",
        }
    }

    /// Summary of the behavior established by this DLL's implementation.
    /// `DllCanUnloadNow` is declared by the spec but has no definition in this
    /// DLL's `main.c`, so this crate intentionally does not invent its result.
    pub const fn behavior(self) -> ExportBehavior {
        match self {
            Self::DllCanUnloadNow => ExportBehavior::DeclarationOnly,
            Self::DllGetActivationFactory => ExportBehavior::ActivationFactoryLookup,
            Self::DllGetClassObject => ExportBehavior::ClassObjectUnavailable,
        }
    }
}

/// Resolve a Wine spec export by its exact, case-sensitive PE name.
pub fn resolve_export(name: &str) -> Option<Export> {
    match name {
        "DllCanUnloadNow" => Some(Export::DllCanUnloadNow),
        "DllGetActivationFactory" => Some(Export::DllGetActivationFactory),
        "DllGetClassObject" => Some(Export::DllGetClassObject),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportBehavior {
    /// Declared in the spec, but not implemented in this DLL's `main.c`.
    DeclarationOnly,
    /// Resolves the one runtime class implemented by this DLL.
    ActivationFactoryLookup,
    /// The implementation always returns `CLASS_E_CLASSNOTAVAILABLE`.
    ClassObjectUnavailable,
}

pub const BACKGROUND_MEDIA_PLAYER_RUNTIME_CLASS: &str =
    "Windows.Media.Playback.BackgroundMediaPlayer";

/// HRESULT outcomes used by the modeled public contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum HResult {
    Ok = 0x0000_0000,
    NoInterface = 0x8000_4002,
    NotImplemented = 0x8000_4001,
    ClassNotAvailable = 0x8004_0111,
}

/// Wine's `DllGetActivationFactory` succeeds only for the declared runtime
/// class. Its returned factory supports the interfaces represented below.
pub fn activation_factory_for(class_name: &str) -> Result<ActivationFactory, HResult> {
    if class_name == BACKGROUND_MEDIA_PLAYER_RUNTIME_CLASS {
        Ok(ActivationFactory)
    } else {
        Err(HResult::ClassNotAvailable)
    }
}

/// `DllGetClassObject` is present in the spec but its Wine implementation is a
/// deterministic `CLASS_E_CLASSNOTAVAILABLE` stub.
pub const fn class_object_result() -> HResult {
    HResult::ClassNotAvailable
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActivationFactory;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactoryInterface {
    Unknown,
    Inspectable,
    AgileObject,
    ActivationFactory,
    BackgroundMediaPlayerStatics,
    Other,
}

impl ActivationFactory {
    /// Interfaces accepted by Wine's factory `QueryInterface` implementation.
    pub const fn query_interface(
        self,
        interface: FactoryInterface,
    ) -> Result<FactoryInterface, HResult> {
        match interface {
            FactoryInterface::Unknown
            | FactoryInterface::Inspectable
            | FactoryInterface::AgileObject
            | FactoryInterface::ActivationFactory
            | FactoryInterface::BackgroundMediaPlayerStatics => Ok(interface),
            FactoryInterface::Other => Err(HResult::NoInterface),
        }
    }
}

/// Methods on Wine's `IBackgroundMediaPlayerStatics` implementation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticsMethod {
    GetCurrent,
    AddMessageReceivedFromBackground,
    RemoveMessageReceivedFromBackground,
    AddMessageReceivedFromForeground,
    RemoveMessageReceivedFromForeground,
    SendMessageToBackground,
    SendMessageToForeground,
    IsMediaPlaying,
    Shutdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticsMethodBehavior {
    /// Lazily activates the MediaPlayer and reuses that instance on later calls.
    SharedCurrentMediaPlayer,
    /// Wine's implementation returns `E_NOTIMPL` for this method.
    NotImplemented,
}

impl StaticsMethod {
    pub const fn behavior(self) -> StaticsMethodBehavior {
        match self {
            Self::GetCurrent => StaticsMethodBehavior::SharedCurrentMediaPlayer,
            Self::AddMessageReceivedFromBackground
            | Self::RemoveMessageReceivedFromBackground
            | Self::AddMessageReceivedFromForeground
            | Self::RemoveMessageReceivedFromForeground
            | Self::SendMessageToBackground
            | Self::SendMessageToForeground
            | Self::IsMediaPlaying
            | Self::Shutdown => StaticsMethodBehavior::NotImplemented,
        }
    }

    /// A fixed result where Wine always returns one. `GetCurrent` can fail
    /// while activating `MediaPlayer`, so its HRESULT is delegated to that call.
    pub const fn fixed_hresult(self) -> Option<HResult> {
        match self.behavior() {
            StaticsMethodBehavior::SharedCurrentMediaPlayer => None,
            StaticsMethodBehavior::NotImplemented => Some(HResult::NotImplemented),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_build_and_export_contract() {
        assert_eq!(MODULE, "windows.media.playback.backgroundmediaplayer.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
        assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);
        for (name, export) in EXPORTS.into_iter().zip([
            Export::DllCanUnloadNow,
            Export::DllGetActivationFactory,
            Export::DllGetClassObject,
        ]) {
            assert_eq!(resolve_export(name), Some(export));
            assert_eq!(export.name(), name);
        }
        assert_eq!(resolve_export("dllgetactivationfactory"), None);
        assert_eq!(resolve_export("UnknownExport"), None);
        assert_eq!(
            Export::DllCanUnloadNow.behavior(),
            ExportBehavior::DeclarationOnly
        );
        assert_eq!(
            Export::DllGetActivationFactory.behavior(),
            ExportBehavior::ActivationFactoryLookup
        );
        assert_eq!(
            Export::DllGetClassObject.behavior(),
            ExportBehavior::ClassObjectUnavailable
        );
    }

    #[test]
    fn activation_factory_lookup_and_interfaces_match_wine_contract() {
        let factory = activation_factory_for(BACKGROUND_MEDIA_PLAYER_RUNTIME_CLASS).unwrap();
        for interface in [
            FactoryInterface::Unknown,
            FactoryInterface::Inspectable,
            FactoryInterface::AgileObject,
            FactoryInterface::ActivationFactory,
            FactoryInterface::BackgroundMediaPlayerStatics,
        ] {
            assert_eq!(factory.query_interface(interface), Ok(interface));
        }
        assert_eq!(
            factory.query_interface(FactoryInterface::Other),
            Err(HResult::NoInterface)
        );

        assert_eq!(
            activation_factory_for("Windows.Media.Playback.MediaPlayer"),
            Err(HResult::ClassNotAvailable)
        );
        assert_eq!(class_object_result(), HResult::ClassNotAvailable);
    }

    #[test]
    fn statics_methods_have_deterministic_wine_outcomes() {
        assert_eq!(
            StaticsMethod::GetCurrent.behavior(),
            StaticsMethodBehavior::SharedCurrentMediaPlayer
        );
        assert_eq!(StaticsMethod::GetCurrent.fixed_hresult(), None);

        for method in [
            StaticsMethod::AddMessageReceivedFromBackground,
            StaticsMethod::RemoveMessageReceivedFromBackground,
            StaticsMethod::AddMessageReceivedFromForeground,
            StaticsMethod::RemoveMessageReceivedFromForeground,
            StaticsMethod::SendMessageToBackground,
            StaticsMethod::SendMessageToForeground,
            StaticsMethod::IsMediaPlaying,
            StaticsMethod::Shutdown,
        ] {
            assert_eq!(method.behavior(), StaticsMethodBehavior::NotImplemented);
            assert_eq!(method.fixed_hresult(), Some(HResult::NotImplemented));
        }
    }
}
