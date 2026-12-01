//! `designmode.c`: a single static factory with both `IDesignModeStatics` interfaces.

use crate::com::{
    is_factory_iid, Guid, Hresult, Interface, E_NOINTERFACE, IID_IDESIGNMODESTATICS,
    IID_IDESIGNMODESTATICS2,
};

/// The stateless DesignMode factory, without reference-count plumbing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesignModeStatics;

impl DesignModeStatics {
    /// `activation_factory_QueryInterface` (also used by both statics interfaces).
    pub fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        let iface = if is_factory_iid(iid) {
            Interface::ActivationFactory
        } else if *iid == IID_IDESIGNMODESTATICS {
            Interface::DesignModeStatics
        } else if *iid == IID_IDESIGNMODESTATICS2 {
            Interface::DesignModeStatics2
        } else {
            return Err(E_NOINTERFACE);
        };
        Ok(iface)
    }

    not_implemented! {
        /// `activation_factory_GetIids`, also reached through the statics interfaces.
        get_iids;
        /// `activation_factory_GetRuntimeClassName`, also reached through the statics interfaces.
        get_runtime_class_name;
        /// `activation_factory_GetTrustLevel`, also reached through the statics interfaces.
        get_trust_level;
        /// `activation_factory_ActivateInstance`.
        activate_instance;
        /// `design_mode_statics_DesignModeEnabled`: Wine leaves the output untouched.
        design_mode_enabled;
        /// `design_mode_statics2_DesignMode2Enabled`: Wine leaves the output untouched.
        design_mode2_enabled;
    }
}
