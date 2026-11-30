//! DirectSound device method behavior from dlls/dsound/dsound.c.

use crate::hresult::{Hresult, DSERR_INVALIDPARAM, DSERR_UNINITIALIZED, DS_OK};

pub const DSCAPS_CERTIFIED: u32 = 0x0000_0040;
pub const DS_CERTIFIED: u32 = 0;
pub const DS_UNCERTIFIED: u32 = 1;
pub const DSSCL_PRIORITY: u32 = 2;

/// Implements IDirectSound8Impl_GetSpeakerConfig's initialization and output handling.
/// The config is present only when the underlying device has been initialized.
pub fn get_speaker_config(device_config: Option<u32>, config: Option<&mut u32>) -> Hresult {
    let Some(device_config) = device_config else {
        return DSERR_UNINITIALIZED;
    };
    let Some(config) = config else {
        return DSERR_INVALIDPARAM;
    };

    *config = device_config;
    DS_OK
}

/// Implements IDirectSound8Impl_SetSpeakerConfig. On Vista and later, setting the
/// configuration is a no-op once the device has been initialized.
pub fn set_speaker_config(initialized: bool, _config: u32) -> Hresult {
    if initialized {
        DS_OK
    } else {
        DSERR_UNINITIALIZED
    }
}

/// Implements IDirectSound8Impl_VerifyCertification for a valid output pointer. Wine checks
/// initialization first, then maps DSCAPS_CERTIFIED to DS_CERTIFIED or DS_UNCERTIFIED.
pub fn verify_certification(device_flags: Option<u32>, certified: &mut u32) -> Hresult {
    let Some(device_flags) = device_flags else {
        return DSERR_UNINITIALIZED;
    };

    *certified = if device_flags & DSCAPS_CERTIFIED != 0 {
        DS_CERTIFIED
    } else {
        DS_UNCERTIFIED
    };
    DS_OK
}

/// Implements IDirectSound8Impl_Compact. The device must be initialized and the cooperative
/// priority must be at least DSSCL_PRIORITY.
pub fn compact(device_priority_level: Option<u32>) -> Hresult {
    let Some(priority_level) = device_priority_level else {
        return DSERR_UNINITIALIZED;
    };

    if priority_level < DSSCL_PRIORITY {
        crate::hresult::DSERR_PRIOLEVELNEEDED
    } else {
        DS_OK
    }
}
