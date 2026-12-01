//! Class dispatch (`main.c`) and the five `factory_QueryInterface` / `factory_ActivateInstance` tables.
use crate::{
    accessibility::AccessibilitySettings, inputpane::InputPane, uisettings::UiSettings,
    uiviewsettings::UiViewSettings, Hresult, Iid, Inspectable, CLASS_E_CLASSNOTAVAILABLE,
    E_NOINTERFACE, E_NOTIMPL,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeClass {
    AccessibilitySettings,
    UiSettings,
    UiViewSettings,
    InputPane,
    CoreWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instance {
    AccessibilitySettings(AccessibilitySettings),
    UiSettings(UiSettings),
    UiViewSettings(UiViewSettings),
    InputPane(InputPane),
}
impl Inspectable for RuntimeClass {}
impl RuntimeClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::AccessibilitySettings => "Windows.UI.ViewManagement.AccessibilitySettings",
            Self::UiSettings => "Windows.UI.ViewManagement.UISettings",
            Self::UiViewSettings => "Windows.UI.ViewManagement.UIViewSettings",
            Self::InputPane => "Windows.UI.ViewManagement.InputPane",
            Self::CoreWindow => "Windows.UI.Core.CoreWindow",
        }
    }
    /// Returns the canonical interface selected by the factory, not a COM pointer.
    /// Statics/interop QI forward to this same dispatch table.
    pub fn query_interface(self, iid: Iid) -> Result<Iid, Hresult> {
        match (self, iid) {
            (_, Iid::IUnknown | Iid::IInspectable | Iid::IActivationFactory)
            | (Self::CoreWindow, Iid::IAgileObject) => Ok(Iid::IActivationFactory),
            (Self::CoreWindow, Iid::ICoreWindowStatic)
            | (Self::UiViewSettings, Iid::IUIViewSettingsInterop | Iid::IUIViewSettingsStatics)
            | (
                Self::InputPane,
                Iid::IInputPaneInterop | Iid::IInputPaneStatics | Iid::IInputPaneStatics2,
            ) => Ok(iid),
            _ => Err(E_NOINTERFACE),
        }
    }
    pub fn activate_instance(self) -> Result<Instance, Hresult> {
        match self {
            Self::AccessibilitySettings => {
                Ok(Instance::AccessibilitySettings(AccessibilitySettings))
            }
            Self::UiSettings => Ok(Instance::UiSettings(UiSettings)),
            Self::UiViewSettings => Ok(Instance::UiViewSettings(UiViewSettings)),
            Self::InputPane => Ok(Instance::InputPane(InputPane)),
            Self::CoreWindow => Err(E_NOTIMPL),
        }
    }
}

pub fn dll_get_activation_factory(name: &str) -> Result<RuntimeClass, Hresult> {
    let name = match name.find('\0') {
        Some(end) => &name[..end],
        None => name,
    };
    match name {
        "Windows.UI.ViewManagement.AccessibilitySettings" => {
            Ok(RuntimeClass::AccessibilitySettings)
        }
        "Windows.UI.ViewManagement.UISettings" => Ok(RuntimeClass::UiSettings),
        "Windows.UI.ViewManagement.UIViewSettings" => Ok(RuntimeClass::UiViewSettings),
        "Windows.UI.ViewManagement.InputPane" => Ok(RuntimeClass::InputPane),
        "Windows.UI.Core.CoreWindow" => Ok(RuntimeClass::CoreWindow),
        _ => Err(CLASS_E_CLASSNOTAVAILABLE),
    }
}

pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}
