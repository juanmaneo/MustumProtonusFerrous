//! `main.c`: input view, versions 2–4, and its statics/factory.

use crate::*;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CoreInputViewStatics;

impl Inspectable for CoreInputViewStatics {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if *iid == IID_IUNKNOWN || *iid == IID_IINSPECTABLE || *iid == IID_IACTIVATIONFACTORY {
            Ok(Interface::ActivationFactory)
        } else if *iid == IID_ICOREINPUTVIEWSTATICS {
            Ok(Interface::CoreInputViewStatics)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl CoreInputViewStatics {
    pub fn activate_instance(&self) -> Hresult {
        E_NOTIMPL
    }

    /// Each call constructs a fresh view; there is no per-thread singleton in C.
    pub fn get_for_current_view(&self) -> CoreInputView {
        CoreInputView
    }
}

/// The reference has no visibility or event-registration state.
#[derive(Debug)]
pub struct CoreInputView;

impl Inspectable for CoreInputView {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == IID_ICOREINPUTVIEW {
            Ok(Interface::CoreInputView)
        } else if *iid == IID_ICOREINPUTVIEW2 {
            Ok(Interface::CoreInputView2)
        } else if *iid == IID_ICOREINPUTVIEW3 {
            Ok(Interface::CoreInputView3)
        } else if *iid == IID_ICOREINPUTVIEW4 {
            Ok(Interface::CoreInputView4)
        } else if *iid == IID_IWEAKREFERENCESOURCE {
            Ok(Interface::WeakReferenceSource)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl CoreInputView {
    /// Handlers are ignored, including NULL, in the C stub. No registration is stored.
    pub fn add_occlusions_changed(&self) -> Result<EventRegistrationToken, Hresult> {
        Ok(DUMMY_EVENT_TOKEN)
    }

    pub fn remove_occlusions_changed(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }

    pub fn get_core_input_view_occlusions(&self) -> VectorView<CoreInputViewOcclusion> {
        Vector::new(OCCLUSION_IIDS).get_view()
    }

    pub fn try_show_primary_view(&self) -> Result<bool, Hresult> {
        Ok(true)
    }

    pub fn try_hide_primary_view(&self) -> Result<bool, Hresult> {
        Ok(true)
    }

    pub fn add_xy_focus_transferring_from_primary_view(
        &self,
    ) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn remove_xy_focus_transferring_from_primary_view(
        &self,
        _token: EventRegistrationToken,
    ) -> Hresult {
        E_NOTIMPL
    }

    pub fn add_xy_focus_transferred_to_primary_view(
        &self,
    ) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn remove_xy_focus_transferred_to_primary_view(
        &self,
        _token: EventRegistrationToken,
    ) -> Hresult {
        E_NOTIMPL
    }

    pub fn try_transfer_xy_focus_to_primary_view(
        &self,
        _origin: Rect,
        _direction: i32,
    ) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn try_show(&self) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn try_show_with_kind(&self, _kind: i32) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn try_hide(&self) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn add_primary_view_showing(&self) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn remove_primary_view_showing(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }

    pub fn add_primary_view_hiding(&self) -> Result<EventRegistrationToken, Hresult> {
        Ok(DUMMY_EVENT_TOKEN)
    }

    pub fn remove_primary_view_hiding(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }
}
