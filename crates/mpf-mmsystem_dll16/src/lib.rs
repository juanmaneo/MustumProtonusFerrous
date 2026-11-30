//! A narrow, portable ABI subset for Wine's `mmsystem.dll16` component.
//!
//! This crate implements the packed MCI time and resource helpers from Wine's
//! `include/mmsystem.h`: `MCI_MAKE_MSF`, the `MCI_MSF_*` extractors,
//! `MCI_MAKE_TMSF`, the `MCI_TMSF_*` extractors, and `MAKEMCIRESOURCE`.
//! These encodings are useful at the Win16 multimedia boundary and are also
//! used by Wine's MCI drivers (the in-project `mpf-mcicda` port cites
//! `dlls/mcicda/mcicda.c` and this header as its source basis).
//!
//! The pinned reference includes `dlls/mmsystem.dll16/mmsystem.c`, its
//! `mmsystem.dll16.spec`, and `Makefile.in`. This crate also models the component's
//! one-time `sound.drv` load decision in `MMSYSTEM_LibMain`; the many WinMM/MCI
//! forwarding wrappers and Win16 task/selector operations remain outside this subset.

/// DLL name from `MODULE` in `dlls/mmsystem.dll16/Makefile.in`.
pub const MODULE_FILE_NAME: &str = "mmsystem.dll16";
/// Number of named entries in `mmsystem.dll16.spec` (including stub exports).
pub const SPEC_EXPORT_COUNT: usize = 166;

/// State of the source's static `done` counter in `MMSYSTEM_LibMain`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DllEntryState {
    sound_driver_loaded: bool,
}

/// Result of the component entry point: Wine always succeeds and requests one
/// `sound.drv` load on the first call only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllEntryResult {
    pub success: bool,
    pub load_sound_driver: bool,
}

/// Models `MMSYSTEM_LibMain`'s one-time `LoadLibrary16("sound.drv")` decision.
pub fn dll_entrypoint(state: &mut DllEntryState) -> DllEntryResult {
    let load_sound_driver = !state.sound_driver_loaded;
    state.sound_driver_loaded = true;
    DllEntryResult {
        success: true,
        load_sound_driver,
    }
}

/// `MCI_FORMAT_MILLISECONDS` from Wine's `include/mmsystem.h`.
pub const MCI_FORMAT_MILLISECONDS: u32 = 0;
/// `MCI_FORMAT_HMS` from Wine's `include/mmsystem.h`.
pub const MCI_FORMAT_HMS: u32 = 1;
/// `MCI_FORMAT_MSF` from Wine's `include/mmsystem.h`.
pub const MCI_FORMAT_MSF: u32 = 2;
/// `MCI_FORMAT_FRAMES` from Wine's `include/mmsystem.h`.
pub const MCI_FORMAT_FRAMES: u32 = 3;
/// `MCI_FORMAT_TMSF` from Wine's `include/mmsystem.h`.
pub const MCI_FORMAT_TMSF: u32 = 4;

/// `MCI_RESOURCE_RETURNED` from Wine's `include/mmsystem.h`.
pub const MCI_RESOURCE_RETURNED: u32 = 0x0001_0000;
/// `MCI_RESOURCE_DRIVER` from Wine's `include/mmsystem.h`.
pub const MCI_RESOURCE_DRIVER: u32 = 0x0010_0000;

/// `MCI_MAKE_MSF`: packs minute, second, and frame into the low three bytes.
pub const fn make_msf(minute: u8, second: u8, frame: u8) -> u32 {
    minute as u32 | ((second as u32) << 8) | ((frame as u32) << 16)
}

/// `MCI_MSF_MINUTE`: extracts the low byte from a packed MSF value.
pub const fn msf_minute(value: u32) -> u8 {
    value as u8
}

/// `MCI_MSF_SECOND`: extracts the second byte from a packed MSF value.
pub const fn msf_second(value: u32) -> u8 {
    (value >> 8) as u8
}

/// `MCI_MSF_FRAME`: extracts the third byte from a packed MSF value.
pub const fn msf_frame(value: u32) -> u8 {
    (value >> 16) as u8
}

/// `MCI_MAKE_TMSF`: packs a track number and an MSF address into a `DWORD`.
pub const fn make_tmsf(track: u8, minute: u8, second: u8, frame: u8) -> u32 {
    track as u32 | (make_msf(minute, second, frame) << 8)
}

/// `MCI_TMSF_TRACK`: extracts the low byte from a packed TMSF value.
pub const fn tmsf_track(value: u32) -> u8 {
    value as u8
}

/// `MCI_TMSF_MINUTE`: extracts the minute byte from a packed TMSF value.
pub const fn tmsf_minute(value: u32) -> u8 {
    (value >> 8) as u8
}

/// `MCI_TMSF_SECOND`: extracts the second byte from a packed TMSF value.
pub const fn tmsf_second(value: u32) -> u8 {
    (value >> 16) as u8
}

/// `MCI_TMSF_FRAME`: extracts the frame byte from a packed TMSF value.
pub const fn tmsf_frame(value: u32) -> u8 {
    (value >> 24) as u8
}

/// `MAKEMCIRESOURCE`: places the low word in bits 0..15 and the high word in bits 16..31.
pub const fn make_mci_resource(low: u32, high: u32) -> u32 {
    (low & 0xffff) | ((high & 0xffff) << 16)
}

/// Extracts the low word of an `MAKEMCIRESOURCE` value.
pub const fn mci_resource_low(value: u32) -> u16 {
    value as u16
}

/// Extracts the high word of an `MAKEMCIRESOURCE` value.
pub const fn mci_resource_high(value: u32) -> u16 {
    (value >> 16) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_identity_and_one_time_driver_load_match_source() {
        assert_eq!(MODULE_FILE_NAME, "mmsystem.dll16");
        assert_eq!(SPEC_EXPORT_COUNT, 166);

        let mut state = DllEntryState::default();
        assert_eq!(
            dll_entrypoint(&mut state),
            DllEntryResult {
                success: true,
                load_sound_driver: true
            }
        );
        assert_eq!(
            dll_entrypoint(&mut state),
            DllEntryResult {
                success: true,
                load_sound_driver: false
            }
        );
    }

    #[test]
    fn mci_format_and_resource_constants_match_header_values() {
        assert_eq!(MCI_FORMAT_MILLISECONDS, 0);
        assert_eq!(MCI_FORMAT_HMS, 1);
        assert_eq!(MCI_FORMAT_MSF, 2);
        assert_eq!(MCI_FORMAT_FRAMES, 3);
        assert_eq!(MCI_FORMAT_TMSF, 4);
        assert_eq!(MCI_RESOURCE_RETURNED, 0x0001_0000);
        assert_eq!(MCI_RESOURCE_DRIVER, 0x0010_0000);
    }

    #[test]
    fn msf_make_extractors_round_trip_fields() {
        let packed = make_msf(0x12, 0x34, 0x56);
        assert_eq!(packed, 0x0056_3412);
        assert_eq!(msf_minute(packed), 0x12);
        assert_eq!(msf_second(packed), 0x34);
        assert_eq!(msf_frame(packed), 0x56);
    }

    #[test]
    fn msf_extractors_ignore_the_unused_high_byte() {
        let packed = 0xabcd_ef01;
        assert_eq!(msf_minute(packed), 0x01);
        assert_eq!(msf_second(packed), 0xef);
        assert_eq!(msf_frame(packed), 0xcd);
    }

    #[test]
    fn msf_zero_and_maximum_bytes_pack_without_losing_bits() {
        assert_eq!(make_msf(0, 0, 0), 0);
        assert_eq!(make_msf(u8::MAX, u8::MAX, u8::MAX), 0x00ff_ffff);
    }

    #[test]
    fn tmsf_make_extractors_round_trip_all_fields() {
        let packed = make_tmsf(0x11, 0x22, 0x33, 0x44);
        assert_eq!(packed, 0x4433_2211);
        assert_eq!(tmsf_track(packed), 0x11);
        assert_eq!(tmsf_minute(packed), 0x22);
        assert_eq!(tmsf_second(packed), 0x33);
        assert_eq!(tmsf_frame(packed), 0x44);
    }

    #[test]
    fn tmsf_zero_and_maximum_fields_pack_without_losing_bits() {
        assert_eq!(make_tmsf(0, 0, 0, 0), 0);
        assert_eq!(make_tmsf(u8::MAX, u8::MAX, u8::MAX, u8::MAX), u32::MAX);
    }

    #[test]
    fn mci_resource_maker_truncates_each_input_to_its_word() {
        assert_eq!(make_mci_resource(0x1234_5678, 0x9abc_def0), 0xdef0_5678);
    }

    #[test]
    fn mci_resource_word_extractors_round_trip() {
        let packed = make_mci_resource(0x1357, 0x2468);
        assert_eq!(mci_resource_low(packed), 0x1357);
        assert_eq!(mci_resource_high(packed), 0x2468);
    }

    #[test]
    fn mci_resource_word_extractors_cover_zero_and_maximum() {
        assert_eq!(mci_resource_low(0), 0);
        assert_eq!(mci_resource_high(0), 0);
        assert_eq!(mci_resource_low(u32::MAX), u16::MAX);
        assert_eq!(mci_resource_high(u32::MAX), u16::MAX);
    }
}
