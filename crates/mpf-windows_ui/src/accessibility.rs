//! `accessibilitysettings.c` instance behavior.
use crate::{
    uisettings::{SystemSettings, HCF_HIGHCONTRASTON},
    EventRegistrationToken, Hresult, Iid, Inspectable, E_FAIL, E_NOINTERFACE, E_NOTIMPL,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessibilitySettings;
impl Inspectable for AccessibilitySettings {}
impl AccessibilitySettings {
    pub fn query_interface(&self, iid: Iid) -> Result<(), Hresult> {
        match iid {
            Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject | Iid::IAccessibilitySettings => {
                Ok(())
            }
            _ => Err(E_NOINTERFACE),
        }
    }
    pub fn high_contrast(&self, system: &SystemSettings) -> Result<bool, Hresult> {
        system
            .high_contrast_flags
            .map(|flags| flags & HCF_HIGHCONTRASTON != 0)
            .ok_or(E_FAIL)
    }
    pub fn high_contrast_scheme(&self) -> Result<String, Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn add_high_contrast_changed(&self) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn remove_high_contrast_changed(&self, _cookie: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }
}
