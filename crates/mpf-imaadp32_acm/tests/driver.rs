use mpf_imaadp32_acm::driver::{
    self, Dispatch, ACMDM_DRIVER_DETAILS, ACMDM_DRIVER_NOTIFY, ACMDM_FILTERTAG_DETAILS,
    ACMDM_FILTER_DETAILS, ACMDM_FORMATTAG_DETAILS, ACMDM_FORMAT_DETAILS, ACMDM_FORMAT_SUGGEST,
    ACMDM_HARDWARE_WAVE_CAPS_INPUT, ACMDM_HARDWARE_WAVE_CAPS_OUTPUT, ACMDM_STREAM_CLOSE,
    ACMDM_STREAM_CONVERT, ACMDM_STREAM_OPEN, ACMDM_STREAM_PREPARE, ACMDM_STREAM_RESET,
    ACMDM_STREAM_SIZE, ACMDM_STREAM_UNPREPARE, CONFIGURE_MESSAGE, CONFIGURE_TITLE, DRVCNF_RESTART,
    DRV_CLOSE, DRV_CONFIGURE, DRV_DISABLE, DRV_ENABLE, DRV_FREE, DRV_INSTALL, DRV_LOAD, DRV_OPEN,
    DRV_QUERYCONFIGURE, DRV_REMOVE, FCC_COMP_UNDEFINED, FCC_TYPE_AUDIOCODEC, MMSYSERR_NOERROR,
    MMSYSERR_NOTSUPPORTED, MM_MICROSOFT, MM_MSFT_ACM_IMAADPCM, SUPPORT_CODEC,
};
use mpf_imaadp32_acm::format::{self, FormatDetails, ACM_FORMATDETAILSF_INDEX};
use mpf_imaadp32_acm::open;
use mpf_imaadp32_acm::{Error, WaveFormat};

fn pcm_format() -> WaveFormat {
    WaveFormat {
        format_tag: 1,
        channels: 1,
        samples_per_sec: 8_000,
        avg_bytes_per_sec: 16_000,
        block_align: 2,
        bits_per_sample: 16,
        cb_size: 0,
        samples_per_block: 0,
    }
}

fn adpcm_format() -> WaveFormat {
    WaveFormat {
        format_tag: 17,
        channels: 1,
        samples_per_sec: 8_000,
        avg_bytes_per_sec: 4_055,
        block_align: 256,
        bits_per_sample: 4,
        cb_size: 2,
        samples_per_block: 505,
    }
}

#[test]
fn driver_details_match_wine_metadata() {
    let details = driver::driver_details();
    assert_eq!(details.fcc_type, FCC_TYPE_AUDIOCODEC);
    assert_eq!(details.fcc_comp, FCC_COMP_UNDEFINED);
    assert_eq!(details.manufacturer_id, MM_MICROSOFT);
    assert_eq!(details.product_id, MM_MSFT_ACM_IMAADPCM);
    assert_eq!(details.acm_version, 0x0332_0000);
    assert_eq!(details.driver_version, 0x0400_0000);
    assert_eq!(details.support, SUPPORT_CODEC);
    assert_eq!(details.format_tags, 2);
    assert_eq!(details.filter_tags, 0);
    assert_eq!(details.icon, None);
    assert_eq!(details.short_name, "Microsoft IMA ADPCM");
    assert_eq!(details.long_name, "Microsoft IMA ADPCM CODEC");
    assert_eq!(details.copyright, "Brought to you by the Wine team...");
    assert_eq!(details.licensing, "Refer to LICENSE file");
    assert_eq!(details.features, "");
}

#[test]
fn dispatch_matches_each_driverproc_message_class() {
    for message in [
        DRV_LOAD,
        DRV_ENABLE,
        DRV_OPEN,
        DRV_CLOSE,
        DRV_DISABLE,
        DRV_FREE,
        DRV_QUERYCONFIGURE,
    ] {
        assert_eq!(driver::dispatch(message), Dispatch::Reply(1));
    }
    assert_eq!(driver::dispatch(DRV_CONFIGURE), Dispatch::Configure);
    assert_eq!(CONFIGURE_MESSAGE, "MSACM IMA ADPCM filter !");
    assert_eq!(CONFIGURE_TITLE, "Wine Driver");
    for message in [DRV_INSTALL, DRV_REMOVE] {
        assert_eq!(driver::dispatch(message), Dispatch::Reply(DRVCNF_RESTART));
    }
    assert_eq!(
        driver::dispatch(ACMDM_DRIVER_NOTIFY),
        Dispatch::Reply(MMSYSERR_NOERROR)
    );
    for message in [ACMDM_STREAM_PREPARE, ACMDM_STREAM_UNPREPARE] {
        assert_eq!(driver::dispatch(message), Dispatch::Reply(MMSYSERR_NOERROR));
    }

    let routes = [
        (ACMDM_DRIVER_DETAILS, Dispatch::DriverDetails),
        (ACMDM_FORMATTAG_DETAILS, Dispatch::FormatTagDetails),
        (ACMDM_FORMAT_DETAILS, Dispatch::FormatDetails),
        (ACMDM_FORMAT_SUGGEST, Dispatch::FormatSuggest),
        (ACMDM_STREAM_OPEN, Dispatch::StreamOpen),
        (ACMDM_STREAM_CLOSE, Dispatch::StreamClose),
        (ACMDM_STREAM_SIZE, Dispatch::StreamSize),
        (ACMDM_STREAM_CONVERT, Dispatch::StreamConvert),
    ];
    for (message, expected) in routes {
        assert_eq!(driver::dispatch(message), expected);
    }

    for message in [
        ACMDM_HARDWARE_WAVE_CAPS_INPUT,
        ACMDM_HARDWARE_WAVE_CAPS_OUTPUT,
        ACMDM_FILTERTAG_DETAILS,
        ACMDM_FILTER_DETAILS,
        ACMDM_STREAM_RESET,
    ] {
        assert_eq!(
            driver::dispatch(message),
            Dispatch::Reply(MMSYSERR_NOTSUPPORTED)
        );
    }
    assert_eq!(driver::dispatch(0x1234), Dispatch::DefDriverProc);
}

#[test]
fn successful_format_details_clear_the_format_name_for_msacm() {
    let mut details = FormatDetails {
        format_tag: 1,
        format_index: 0,
        support: 0,
        format: WaveFormat {
            format_tag: 0,
            channels: 0,
            samples_per_sec: 0,
            avg_bytes_per_sec: 0,
            block_align: 0,
            bits_per_sample: 0,
            cb_size: 0,
            samples_per_block: 0,
        },
        format_name: String::from("stale format label"),
    };

    format::format_details(&mut details, ACM_FORMATDETAILSF_INDEX)
        .expect("the first PCM format row should be available");

    assert!(details.format_name.is_empty());
    assert_eq!(details.support, SUPPORT_CODEC);
    assert_eq!(
        details.format,
        WaveFormat {
            format_tag: 1,
            channels: 1,
            samples_per_sec: 8_000,
            avg_bytes_per_sec: 8_000,
            block_align: 1,
            bits_per_sample: 8,
            cb_size: 0,
            samples_per_block: 0,
        }
    );
}

#[test]
fn failed_format_details_preserve_the_format_name() {
    let mut details = FormatDetails {
        format_tag: 1,
        format_index: 0,
        support: 7,
        format: pcm_format(),
        format_name: String::from("keep this value"),
    };

    assert_eq!(
        format::format_details(&mut details, 9),
        Err(Error::NotSupported)
    );
    assert_eq!(details.format_name, "keep this value");
    assert_eq!(details.support, 7);
}

#[test]
fn stream_close_consumes_a_successfully_opened_stream() {
    let stream = open::stream_open(0, &pcm_format(), &adpcm_format())
        .expect("the standard mono PCM-to-ADPCM stream should open");

    assert_eq!(driver::stream_close(stream), MMSYSERR_NOERROR);
}
