//! `services.c`: services manager and its static activation factory.

use crate::*;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CoreTextServicesManagerStatics;

impl Inspectable for CoreTextServicesManagerStatics {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == IID_IACTIVATIONFACTORY {
            Ok(Interface::ActivationFactory)
        } else if *iid == IID_ICORETEXTSERVICESMANAGERSTATICS {
            Ok(Interface::CoreTextServicesManagerStatics)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl CoreTextServicesManagerStatics {
    /// Unlike the input-view factory, this stub succeeds but never writes an instance.
    pub fn activate_instance(&self) -> Hresult {
        S_OK
    }

    pub fn get_for_current_view(&self) -> CoreTextServicesManager {
        CoreTextServicesManager
    }
}

#[derive(Debug)]
pub struct CoreTextServicesManager;

impl Inspectable for CoreTextServicesManager {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == IID_ICORETEXTSERVICESMANAGER {
            Ok(Interface::CoreTextServicesManager)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    fn get_trust_level(&self) -> Result<TrustLevel, Hresult> {
        Ok(TrustLevel::FullTrust)
    }
}

impl CoreTextServicesManager {
    pub fn get_input_language(&self) -> Hresult {
        E_NOTIMPL
    }

    pub fn add_input_language_changed(&self) -> Result<EventRegistrationToken, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn remove_input_language_changed(&self, _token: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }

    pub fn create_edit_context(&self) -> Hresult {
        E_NOTIMPL
    }
}
