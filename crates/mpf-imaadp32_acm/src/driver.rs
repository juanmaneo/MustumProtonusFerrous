//! Driver metadata, stream teardown, and `ADPCM_DriverProc` message routing.

use std::num::NonZeroUsize;

use crate::open::Stream;

/// The `LRESULT` type used by `ADPCM_DriverProc`.
pub type LResult = isize;

/// `MMSYSERR_NOERROR`.
pub const MMSYSERR_NOERROR: LResult = 0;
/// `MMSYSERR_NOTSUPPORTED`.
pub const MMSYSERR_NOTSUPPORTED: LResult = 8;

/// `DRVCNF_RESTART`.
pub const DRVCNF_RESTART: LResult = 2;
/// The `DRV_CONFIGURE` message text passed to `MessageBoxA`.
pub const CONFIGURE_MESSAGE: &str = "MSACM IMA ADPCM filter !";
/// The `DRV_CONFIGURE` dialog title passed to `MessageBoxA`.
pub const CONFIGURE_TITLE: &str = "Wine Driver";

/// `DRV_LOAD`.
pub const DRV_LOAD: u32 = 1;
/// `DRV_ENABLE`.
pub const DRV_ENABLE: u32 = 2;
/// `DRV_OPEN`.
pub const DRV_OPEN: u32 = 3;
/// `DRV_CLOSE`.
pub const DRV_CLOSE: u32 = 4;
/// `DRV_DISABLE`.
pub const DRV_DISABLE: u32 = 5;
/// `DRV_FREE`.
pub const DRV_FREE: u32 = 6;
/// `DRV_CONFIGURE`.
pub const DRV_CONFIGURE: u32 = 7;
/// `DRV_QUERYCONFIGURE`.
pub const DRV_QUERYCONFIGURE: u32 = 8;
/// `DRV_INSTALL`.
pub const DRV_INSTALL: u32 = 9;
/// `DRV_REMOVE`.
pub const DRV_REMOVE: u32 = 10;

/// The first ACM driver message, `ACMDM_BASE`.
pub const ACMDM_BASE: u32 = 0x6000;
/// `ACMDM_DRIVER_NOTIFY`.
pub const ACMDM_DRIVER_NOTIFY: u32 = ACMDM_BASE + 1;
/// `ACMDM_DRIVER_DETAILS`.
pub const ACMDM_DRIVER_DETAILS: u32 = ACMDM_BASE + 10;
/// `ACMDM_HARDWARE_WAVE_CAPS_INPUT`.
pub const ACMDM_HARDWARE_WAVE_CAPS_INPUT: u32 = ACMDM_BASE + 20;
/// `ACMDM_HARDWARE_WAVE_CAPS_OUTPUT`.
pub const ACMDM_HARDWARE_WAVE_CAPS_OUTPUT: u32 = ACMDM_BASE + 21;
/// `ACMDM_FORMATTAG_DETAILS`.
pub const ACMDM_FORMATTAG_DETAILS: u32 = ACMDM_BASE + 25;
/// `ACMDM_FORMAT_DETAILS`.
pub const ACMDM_FORMAT_DETAILS: u32 = ACMDM_BASE + 26;
/// `ACMDM_FORMAT_SUGGEST`.
pub const ACMDM_FORMAT_SUGGEST: u32 = ACMDM_BASE + 27;
/// `ACMDM_FILTERTAG_DETAILS`.
pub const ACMDM_FILTERTAG_DETAILS: u32 = ACMDM_BASE + 50;
/// `ACMDM_FILTER_DETAILS`.
pub const ACMDM_FILTER_DETAILS: u32 = ACMDM_BASE + 51;
/// `ACMDM_STREAM_OPEN`.
pub const ACMDM_STREAM_OPEN: u32 = ACMDM_BASE + 76;
/// `ACMDM_STREAM_CLOSE`.
pub const ACMDM_STREAM_CLOSE: u32 = ACMDM_BASE + 77;
/// `ACMDM_STREAM_SIZE`.
pub const ACMDM_STREAM_SIZE: u32 = ACMDM_BASE + 78;
/// `ACMDM_STREAM_CONVERT`.
pub const ACMDM_STREAM_CONVERT: u32 = ACMDM_BASE + 79;
/// `ACMDM_STREAM_RESET`.
pub const ACMDM_STREAM_RESET: u32 = ACMDM_BASE + 80;
/// `ACMDM_STREAM_PREPARE`.
pub const ACMDM_STREAM_PREPARE: u32 = ACMDM_BASE + 81;
/// `ACMDM_STREAM_UNPREPARE`.
pub const ACMDM_STREAM_UNPREPARE: u32 = ACMDM_BASE + 82;

/// `ACMDRIVERDETAILS_FCCTYPE_AUDIOCODEC` (`mmioFOURCC('a', 'u', 'd', 'c')`).
pub const FCC_TYPE_AUDIOCODEC: u32 = u32::from_le_bytes(*b"audc");
/// `ACMDRIVERDETAILS_FCCCOMP_UNDEFINED`.
pub const FCC_COMP_UNDEFINED: u32 = 0;
/// `ACMDRIVERDETAILS_SUPPORTF_CODEC`.
pub const SUPPORT_CODEC: u32 = 1;
/// `MM_MICROSOFT`.
pub const MM_MICROSOFT: u16 = 1;
/// `MM_MSFT_ACM_IMAADPCM`.
pub const MM_MSFT_ACM_IMAADPCM: u16 = 0x22;

/// The `ACMDRIVERDETAILSW` fields filled by `ADPCM_DriverDetails`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverDetails {
    /// `fccType`, the audio-codec four-character code.
    pub fcc_type: u32,
    /// `fccComp`, the undefined component code.
    pub fcc_comp: u32,
    /// `wMid`, the manufacturer identifier.
    pub manufacturer_id: u16,
    /// `wPid`, the IMA ADPCM product identifier.
    pub product_id: u16,
    /// `vdwACM`, the ACM version.
    pub acm_version: u32,
    /// `vdwDriver`, the driver version.
    pub driver_version: u32,
    /// `fdwSupport`, the codec support flag.
    pub support: u32,
    /// `cFormatTags`, the number of format tags.
    pub format_tags: u32,
    /// `cFilterTags`, the number of filter tags.
    pub filter_tags: u32,
    /// `hicon`, always null in Wine's driver details.
    pub icon: Option<NonZeroUsize>,
    /// `szShortName`, the driver's short name.
    pub short_name: &'static str,
    /// `szLongName`, the driver's long name.
    pub long_name: &'static str,
    /// `szCopyright`, the copyright string.
    pub copyright: &'static str,
    /// `szLicensing`, the licensing string.
    pub licensing: &'static str,
    /// `szFeatures`, empty in Wine's driver details.
    pub features: &'static str,
}

/// The handler or result selected by `ADPCM_DriverProc` for a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dispatch {
    /// The driver returns this result without further handling.
    Reply(LResult),
    /// `DRV_CONFIGURE`: the native driver shows its configure dialog and returns 1.
    Configure,
    /// The caller should invoke [`driver_details`].
    DriverDetails,
    /// The caller should invoke the format-tag detail handler.
    FormatTagDetails,
    /// The caller should invoke the format detail handler.
    FormatDetails,
    /// The caller should invoke the format suggestion handler.
    FormatSuggest,
    /// The caller should invoke [`crate::open::stream_open`].
    StreamOpen,
    /// The caller should release the owned stream and return `MMSYSERR_NOERROR`.
    StreamClose,
    /// The caller should invoke [`crate::size::stream_size`].
    StreamSize,
    /// The caller should invoke [`crate::convert::stream_convert`].
    StreamConvert,
    /// The native entry point forwards the message to `DefDriverProc`.
    DefDriverProc,
}

/// Returns the constant metadata written by `ADPCM_DriverDetails`.
#[must_use]
pub fn driver_details() -> DriverDetails {
    DriverDetails {
        fcc_type: FCC_TYPE_AUDIOCODEC,
        fcc_comp: FCC_COMP_UNDEFINED,
        manufacturer_id: MM_MICROSOFT,
        product_id: MM_MSFT_ACM_IMAADPCM,
        acm_version: 0x0332_0000,
        driver_version: 0x0400_0000,
        support: SUPPORT_CODEC,
        format_tags: 2,
        filter_tags: 0,
        icon: None,
        short_name: "Microsoft IMA ADPCM",
        long_name: "Microsoft IMA ADPCM CODEC",
        copyright: "Brought to you by the Wine team...",
        licensing: "Refer to LICENSE file",
        features: "",
    }
}

/// Consumes a stream, corresponding to `ADPCM_StreamClose`'s release of its
/// per-stream state, and returns `MMSYSERR_NOERROR`.
#[must_use]
pub fn stream_close(_stream: Stream) -> LResult {
    MMSYSERR_NOERROR
}

/// Selects the result or handler used by `ADPCM_DriverProc` for `message`.
#[must_use]
pub fn dispatch(message: u32) -> Dispatch {
    match message {
        DRV_LOAD | DRV_ENABLE | DRV_OPEN | DRV_CLOSE | DRV_DISABLE | DRV_FREE
        | DRV_QUERYCONFIGURE => Dispatch::Reply(1),
        DRV_CONFIGURE => Dispatch::Configure,
        DRV_INSTALL | DRV_REMOVE => Dispatch::Reply(DRVCNF_RESTART),
        ACMDM_DRIVER_NOTIFY | ACMDM_STREAM_PREPARE | ACMDM_STREAM_UNPREPARE => {
            Dispatch::Reply(MMSYSERR_NOERROR)
        }
        ACMDM_DRIVER_DETAILS => Dispatch::DriverDetails,
        ACMDM_FORMATTAG_DETAILS => Dispatch::FormatTagDetails,
        ACMDM_FORMAT_DETAILS => Dispatch::FormatDetails,
        ACMDM_FORMAT_SUGGEST => Dispatch::FormatSuggest,
        ACMDM_STREAM_OPEN => Dispatch::StreamOpen,
        ACMDM_STREAM_CLOSE => Dispatch::StreamClose,
        ACMDM_STREAM_SIZE => Dispatch::StreamSize,
        ACMDM_STREAM_CONVERT => Dispatch::StreamConvert,
        ACMDM_HARDWARE_WAVE_CAPS_INPUT
        | ACMDM_HARDWARE_WAVE_CAPS_OUTPUT
        | ACMDM_FILTERTAG_DETAILS
        | ACMDM_FILTER_DETAILS
        | ACMDM_STREAM_RESET => Dispatch::Reply(MMSYSERR_NOTSUPPORTED),
        _ => Dispatch::DefDriverProc,
    }
}
