//! DirectSound device method behavior from dlls/dsound/dsound.c.

use crate::hresult::{Hresult, DSERR_INVALIDPARAM, DSERR_UNINITIALIZED, DS_OK};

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
