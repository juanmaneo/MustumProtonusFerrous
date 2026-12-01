//! `inputpane.c` instance and static entry points.
use crate::{EventRegistrationToken, Hresult, Iid, Inspectable, E_NOINTERFACE, E_NOTIMPL, S_OK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputPaneInterface {
    InputPane,
    InputPane2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputPane;
impl Inspectable for InputPane {}
impl InputPane {
    pub fn query_interface(&self, iid: Iid) -> Result<InputPaneInterface, Hresult> {
        match iid {
            Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject | Iid::IInputPane => {
                Ok(InputPaneInterface::InputPane)
            }
            Iid::IInputPane2 => Ok(InputPaneInterface::InputPane2),
            _ => Err(E_NOINTERFACE),
        }
    }
    pub fn add_showing(&self) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn remove_showing(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }
    pub fn add_hiding(&self) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn remove_hiding(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }
    pub fn occluded_rect(&self) -> Result<(f32, f32, f32, f32), Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn try_show(&self) -> bool {
        false
    }
    /// The C stub returns `S_OK` without changing the supplied result.
    pub fn try_hide(&self, _result: &mut bool) -> Hresult {
        S_OK
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputPaneStatics;
impl Inspectable for InputPaneStatics {}
impl InputPaneStatics {
    /// `riid` is ignored in the C implementation.
    pub fn get_for_window(&self, _riid: Iid) -> InputPane {
        InputPane
    }
    pub fn get_for_current_view(&self) -> InputPane {
        InputPane
    }
    pub fn get_for_ui_context(&self) -> InputPane {
        InputPane
    }
}
