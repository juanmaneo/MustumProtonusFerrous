//! DirectSound device method behavior from dlls/dsound/dsound.c.

use crate::hresult::{Hresult, DSERR_INVALIDPARAM, DSERR_UNINITIALIZED, DS_OK};

pub const DSCAPS_CERTIFIED: u32 = 0x0000_0040;
pub const DS_CERTIFIED: u32 = 0;
pub const DS_UNCERTIFIED: u32 = 1;
pub const DSSCL_NORMAL: u32 = 1;
pub const DSSCL_PRIORITY: u32 = 2;
pub const DSSCL_EXCLUSIVE: u32 = 3;
pub const DSSCL_WRITEPRIMARY: u32 = 4;
pub const DSCAPS_SIZE: u32 = 24 * 4;

/// Portable representation of the 32-bit DSCAPS fields used by Wine's GetCaps implementation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirectSoundCaps {
    pub size: u32,
    pub flags: u32,
    pub min_secondary_sample_rate: u32,
    pub max_secondary_sample_rate: u32,
    pub primary_buffers: u32,
    pub max_hw_mixing_all_buffers: u32,
    pub max_hw_mixing_static_buffers: u32,
    pub max_hw_mixing_streaming_buffers: u32,
    pub free_hw_mixing_all_buffers: u32,
    pub free_hw_mixing_static_buffers: u32,
    pub free_hw_mixing_streaming_buffers: u32,
    pub max_hw_3d_all_buffers: u32,
    pub max_hw_3d_static_buffers: u32,
    pub max_hw_3d_streaming_buffers: u32,
    pub free_hw_3d_all_buffers: u32,
    pub free_hw_3d_static_buffers: u32,
    pub free_hw_3d_streaming_buffers: u32,
    pub total_hw_mem_bytes: u32,
    pub free_hw_mem_bytes: u32,
    pub max_contig_free_hw_mem_bytes: u32,
    pub unlock_transfer_rate_hw_buffers: u32,
    pub play_cpu_overhead_sw_buffers: u32,
    pub reserved1: u32,
    pub reserved2: u32,
}

/// Implements IDirectSound8Impl_GetCaps. Wine currently fills both static and streaming free-
/// mixing fields from the all-buffers value.
pub fn get_caps(
    device_caps: Option<&DirectSoundCaps>,
    caps: Option<&mut DirectSoundCaps>,
) -> Hresult {
    let Some(device_caps) = device_caps else {
        return DSERR_UNINITIALIZED;
    };
    let Some(caps) = caps else {
        return DSERR_INVALIDPARAM;
    };
    if caps.size < DSCAPS_SIZE {
        return DSERR_INVALIDPARAM;
    }

    caps.flags = device_caps.flags;
    caps.min_secondary_sample_rate = device_caps.min_secondary_sample_rate;
    caps.max_secondary_sample_rate = device_caps.max_secondary_sample_rate;
    caps.primary_buffers = device_caps.primary_buffers;
    caps.max_hw_mixing_all_buffers = device_caps.max_hw_mixing_all_buffers;
    caps.max_hw_mixing_static_buffers = device_caps.max_hw_mixing_static_buffers;
    caps.max_hw_mixing_streaming_buffers = device_caps.max_hw_mixing_streaming_buffers;
    caps.free_hw_mixing_all_buffers = device_caps.free_hw_mixing_all_buffers;
    caps.free_hw_mixing_static_buffers = device_caps.free_hw_mixing_all_buffers;
    caps.free_hw_mixing_streaming_buffers = device_caps.free_hw_mixing_all_buffers;
    caps.max_hw_3d_all_buffers = device_caps.max_hw_3d_all_buffers;
    caps.max_hw_3d_static_buffers = device_caps.max_hw_3d_static_buffers;
    caps.max_hw_3d_streaming_buffers = device_caps.max_hw_3d_streaming_buffers;
    caps.free_hw_3d_all_buffers = device_caps.free_hw_3d_all_buffers;
    caps.free_hw_3d_static_buffers = device_caps.free_hw_3d_static_buffers;
    caps.free_hw_3d_streaming_buffers = device_caps.free_hw_3d_streaming_buffers;
    caps.total_hw_mem_bytes = device_caps.total_hw_mem_bytes;
    caps.free_hw_mem_bytes = device_caps.free_hw_mem_bytes;
    caps.max_contig_free_hw_mem_bytes = device_caps.max_contig_free_hw_mem_bytes;
    caps.unlock_transfer_rate_hw_buffers = device_caps.unlock_transfer_rate_hw_buffers;
    caps.play_cpu_overhead_sw_buffers = device_caps.play_cpu_overhead_sw_buffers;
    DS_OK
}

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

/// Implements IDirectSound8Impl_SetCooperativeLevel, excluding the device locks. Reopening is
/// delegated so the caller can supply the result of DSOUND_ReopenDevice.
pub fn set_cooperative_level(
    current_priority_level: Option<u32>,
    requested_priority_level: u32,
    reopen_device: impl FnOnce(bool) -> Hresult,
) -> (Hresult, Option<u32>) {
    let Some(current_priority_level) = current_priority_level else {
        return (DSERR_UNINITIALIZED, None);
    };

    let status = if (requested_priority_level == DSSCL_WRITEPRIMARY)
        != (current_priority_level == DSSCL_WRITEPRIMARY)
    {
        reopen_device(requested_priority_level == DSSCL_WRITEPRIMARY)
    } else {
        DS_OK
    };

    if status as i32 >= 0 {
        (status, Some(requested_priority_level))
    } else {
        (status, Some(current_priority_level))
    }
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
