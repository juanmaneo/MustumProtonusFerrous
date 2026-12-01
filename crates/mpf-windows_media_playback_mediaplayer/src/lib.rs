//! Build-contract subset of Wine `dlls/windows.media.playback.mediaplayer`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.media.playback.mediaplayer.dll";
pub const IMPORTS: &str = "combase user32";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// Runtime class handled by Wine's `DllGetActivationFactory` implementation.
pub const MEDIA_PLAYER_RUNTIME_CLASS: &str = "Windows.Media.Playback.MediaPlayer";

/// Activation factory available from this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActivationFactory {
    MediaPlayer,
}

/// Maps a WinRT runtime-class name to the activation factory Wine exposes.
///
/// Wine compares the requested class name exactly and returns
/// `CLASS_E_CLASSNOTAVAILABLE` for any other name.
pub fn activation_factory_for_runtime_class(class_name: &str) -> Option<ActivationFactory> {
    (class_name == MEDIA_PLAYER_RUNTIME_CLASS).then_some(ActivationFactory::MediaPlayer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_factory_matches_the_supported_runtime_class_exactly() {
        assert_eq!(
            activation_factory_for_runtime_class(MEDIA_PLAYER_RUNTIME_CLASS),
            Some(ActivationFactory::MediaPlayer)
        );
        assert_eq!(
            activation_factory_for_runtime_class("Windows.Media.Playback.OtherPlayer"),
            None
        );
        assert_eq!(
            activation_factory_for_runtime_class("windows.media.playback.mediaplayer"),
            None
        );
        assert_eq!(
            activation_factory_for_runtime_class("Windows.Media.Playback.MediaPlayer "),
            None
        );
    }

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.media.playback.mediaplayer.dll");
        assert_eq!(IMPORTS, "combase user32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
