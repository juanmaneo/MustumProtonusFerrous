//! `uiviewsettings.c` instance and static entry points.
use crate::{Hresult, Iid, Inspectable, E_NOINTERFACE, E_NOTIMPL};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserInteractionMode {
    Mouse = 0,
    Touch = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiViewSettings;
impl Inspectable for UiViewSettings {}
impl UiViewSettings {
    pub fn query_interface(&self, iid: Iid) -> Result<(), Hresult> {
        match iid {
            Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject | Iid::IUIViewSettings => Ok(()),
            _ => Err(E_NOINTERFACE),
        }
    }
    pub fn user_interaction_mode(&self) -> Result<UserInteractionMode, Hresult> {
        Err(E_NOTIMPL)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiViewSettingsStatics;
impl Inspectable for UiViewSettingsStatics {}
impl UiViewSettingsStatics {
    /// `riid` is ignored in the C implementation.
    pub fn get_for_window(&self, _riid: Iid) -> UiViewSettings {
        UiViewSettings
    }
    pub fn get_for_current_view(&self) -> UiViewSettings {
        UiViewSettings
    }
}
