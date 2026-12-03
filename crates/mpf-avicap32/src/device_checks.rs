//! Public-API checks derived from Wine's v4l.c and avicap32_main.c.

use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;

const FD: Fd = 3;
const EIO: Errno = 5;

struct FakeBackend {
    kind: NodeKind,
    open: Result<Fd, Errno>,
    queries: RefCell<VecDeque<Result<V4l2Capability, Errno>>>,
    calls: RefCell<Vec<String>>,
}

impl V4l2Backend for FakeBackend {
    fn node_kind(&self, path: &str) -> NodeKind {
        self.calls.borrow_mut().push(format!("stat {path}"));
        self.kind
    }

    fn open(&self, path: &str) -> Result<Fd, Errno> {
        self.calls.borrow_mut().push(format!("open {path}"));
        self.open
    }

    fn query_capabilities(&self, fd: Fd) -> Result<V4l2Capability, Errno> {
        self.calls.borrow_mut().push(format!("querycap {fd}"));
        self.queries
            .borrow_mut()
            .pop_front()
            .expect("the test script supplies every expected ioctl result")
    }

    fn close(&self, fd: Fd) {
        self.calls.borrow_mut().push(format!("close {fd}"));
    }
}

fn backend(
    kind: NodeKind,
    open: Result<Fd, Errno>,
    queries: Vec<Result<V4l2Capability, Errno>>,
) -> FakeBackend {
    FakeBackend {
        kind,
        open,
        queries: RefCell::new(queries.into()),
        calls: RefCell::new(Vec::new()),
    }
}

fn fixed<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut result = [0; N];
    let count = bytes.len().min(N);
    result[..count].copy_from_slice(&bytes[..count]);
    result
}

fn units(text: &str) -> [u16; CAP_DESC_MAX] {
    let mut result = [0; CAP_DESC_MAX];
    for (dst, src) in result.iter_mut().zip(text.encode_utf16()) {
        *dst = src;
    }
    result
}

fn capture(card: &[u8], driver: &[u8], version: u32) -> V4l2Capability {
    V4l2Capability {
        card: fixed(card),
        driver: fixed(driver),
        version,
        capabilities: V4L2_CAP_VIDEO_CAPTURE,
        device_caps: 0,
    }
}

fn camera() -> FakeBackend {
    backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Ok(capture(b"Camera", b"drv", 0x0001_0203))],
    )
}

#[test]
fn errno_and_fd_constants_match_linux() {
    // EINTR is errno 4 on Linux; v4l.c retries only that errno in xioctl.
    assert_eq!(EINTR, 4);
    assert_eq!(EIO, 5);
}

#[test]
fn stat_failures_do_not_open_or_query_device() {
    for (kind, error) in [
        (NodeKind::Missing, DeviceError::NotFound),
        (NodeKind::Other, DeviceError::NotCharacterDevice),
    ] {
        let host = backend(kind, Err(EIO), vec![]);
        assert_eq!(get_device_desc(&host, 65535), Err(error));
        assert_eq!(*host.calls.borrow(), ["stat /dev/video65535"]);
    }
}

#[test]
fn open_failure_reports_status_without_query_or_close() {
    let host = backend(NodeKind::CharacterDevice, Err(EIO), vec![]);
    assert_eq!(get_device_desc(&host, 3), Err(DeviceError::OpenFailed));
    assert_eq!(
        *host.calls.borrow(),
        ["stat /dev/video3", "open /dev/video3"]
    );
}

#[test]
fn query_failure_closes_the_opened_descriptor() {
    let host = backend(NodeKind::CharacterDevice, Ok(FD), vec![Err(EIO)]);
    assert_eq!(get_device_desc(&host, 3), Err(DeviceError::QueryFailed));
    assert_eq!(
        *host.calls.borrow(),
        [
            "stat /dev/video3",
            "open /dev/video3",
            "querycap 3",
            "close 3"
        ]
    );
}

#[test]
fn interrupted_queries_are_retried_until_they_complete() {
    let host = backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Err(EINTR), Err(EINTR), Ok(capture(b"Camera", b"drv", 0))],
    );
    assert!(get_device_desc(&host, 3).is_ok());
    assert_eq!(
        *host.calls.borrow(),
        [
            "stat /dev/video3",
            "open /dev/video3",
            "querycap 3",
            "querycap 3",
            "querycap 3",
            "close 3",
        ]
    );
}

#[test]
fn other_query_errors_are_not_retried() {
    let host = backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Err(EIO), Ok(capture(b"Camera", b"drv", 0))],
    );
    assert_eq!(get_device_desc(&host, 3), Err(DeviceError::QueryFailed));
    assert_eq!(
        *host.calls.borrow(),
        [
            "stat /dev/video3",
            "open /dev/video3",
            "querycap 3",
            "close 3"
        ]
    );
}

#[test]
fn only_capture_devices_produce_descriptions_and_always_close() {
    for (capabilities, device_caps, succeeds) in [
        (0, 1, false),
        (2, 0, false),
        (1, 0, true),
        (V4L2_CAP_DEVICE_CAPS | 1, 0, false),
        (V4L2_CAP_DEVICE_CAPS, 1, true),
    ] {
        let mut caps = capture(b"Camera", b"drv", 0);
        caps.capabilities = capabilities;
        caps.device_caps = device_caps;
        let host = backend(NodeKind::CharacterDevice, Ok(FD), vec![Ok(caps)]);
        let result = get_device_desc(&host, 0);
        if succeeds {
            assert!(result.is_ok());
        } else {
            assert_eq!(result, Err(DeviceError::NotCaptureDevice));
        }
        assert_eq!(
            host.calls.borrow().last().map(String::as_str),
            Some("close 3")
        );
    }
}

#[test]
fn capture_description_formats_both_fields_and_stops_at_nul() {
    let host = backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Ok(capture(
            b"HD Webcam\0ignored",
            b"uvcvideo\0junk",
            0x0005_0f08,
        ))],
    );
    assert_eq!(
        get_device_desc(&host, 12),
        Ok(DeviceDescription {
            name: units("HD Webcam"),
            version: units("uvcvideo v5.15.8"),
        })
    );
    assert_eq!(
        *host.calls.borrow(),
        [
            "stat /dev/video12",
            "open /dev/video12",
            "querycap 3",
            "close 3"
        ]
    );
}

#[test]
fn card_buffer_is_bounded_and_empty_strings_terminate() {
    // A missing C terminator is safely bounded to the array, not read past it.
    let host = backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Ok(capture(&[b'c'; 32], b"drv", 0))],
    );
    let mut name = [u16::from(b'c'); 32];
    name[31] = 0;
    assert_eq!(
        get_device_desc(&host, 0),
        Ok(DeviceDescription {
            name,
            version: units("drv v0.0.0"),
        })
    );
    let host = backend(
        NodeKind::CharacterDevice,
        Ok(FD),
        vec![Ok(capture(b"", b"", 0))],
    );
    assert_eq!(
        get_device_desc(&host, 0),
        Ok(DeviceDescription {
            name: [0; 32],
            version: units(" v0.0.0"),
        })
    );
}

#[test]
fn non_ascii_conversion_is_explicitly_unsupported() {
    for caps in [
        capture(b"caf\xe9", b"drv", 0),
        capture(b"Camera", b"dr\xff", 0),
    ] {
        let host = backend(NodeKind::CharacterDevice, Ok(FD), vec![Ok(caps)]);
        assert_eq!(get_device_desc(&host, 0), Err(DeviceError::NonAsciiText));
        assert_eq!(
            host.calls.borrow().last().map(String::as_str),
            Some("close 3")
        );
    }
    let mut caps = capture(&[b'c'; 32], b"drv", 0);
    caps.card[31] = 0xff;
    let host = backend(NodeKind::CharacterDevice, Ok(FD), vec![Ok(caps)]);
    assert!(get_device_desc(&host, 0).is_ok());
}

#[test]
fn stub_build_without_v4l2_reports_not_implemented() {
    assert_eq!(
        get_device_desc_without_v4l2(),
        Err(DeviceError::NotImplemented)
    );
}

#[test]
fn wide_wrapper_copies_independent_lengths_and_preserves_tail() {
    let mut name = [0xffff; 8];
    let mut version = [0xffff; 16];
    assert_eq!(
        cap_get_driver_description_w(&camera(), 0, &mut name, 4, &mut version, 16),
        Ok(())
    );
    assert_eq!(name, [67, 97, 109, 0, 0xffff, 0xffff, 0xffff, 0xffff]);
    assert_eq!(&version[..11], &units("drv v1.2.3")[..11]);
    assert_eq!(version[11], 0xffff);
}

#[test]
fn wide_wrapper_zero_count_and_errors_leave_outputs_untouched() {
    let mut name = [0x1234; 4];
    let mut version = [0x5678; 4];
    assert_eq!(
        cap_get_driver_description_w(&camera(), 0, &mut name, 0, &mut version, 0),
        Ok(())
    );
    let host = backend(NodeKind::Missing, Err(EIO), vec![]);
    assert_eq!(
        cap_get_driver_description_w(&host, 0, &mut name, 4, &mut version, 4),
        Err(DeviceError::NotFound)
    );
    assert_eq!(name, [0x1234; 4]);
    assert_eq!(version, [0x5678; 4]);
}

#[test]
fn wide_wrapper_negative_counts_are_unsigned_but_slice_bounded() {
    let mut name = [0xffff; 3];
    assert_eq!(
        cap_get_driver_description_w(&camera(), 0, &mut name, -1, &mut [], 32),
        Ok(())
    );
    assert_eq!(name, [67, 97, 0]);
}

#[test]
fn ansi_wrapper_converts_both_outputs_and_preserves_tail() {
    let mut name = [0xff; 16];
    let mut version = [0xff; 16];
    assert_eq!(
        cap_get_driver_description_a(&camera(), 0, &mut name, 16, &mut version, 16),
        Ok(())
    );
    assert_eq!(&name[..7], b"Camera\0");
    assert_eq!(name[7], 0xff);
    assert_eq!(&version[..11], b"drv v1.2.3\0");
    assert_eq!(version[11], 0xff);
}

#[test]
fn ansi_wrapper_ignores_conversion_failures_and_still_converts_version() {
    let mut name = [0xff; 3];
    let mut version = [0xff; 16];
    assert_eq!(
        cap_get_driver_description_a(&camera(), 0, &mut name, 3, &mut version, 16),
        Ok(())
    );
    assert_eq!(name, *b"Cam");
    assert_eq!(&version[..11], b"drv v1.2.3\0");
    for count in [0, -1] {
        let mut name = [0xff; 3];
        let mut version = [0xff; 3];
        assert_eq!(
            cap_get_driver_description_a(&camera(), 0, &mut name, count, &mut version, count),
            Ok(())
        );
        assert_eq!(name, [0xff; 3]);
        assert_eq!(version, [0xff; 3]);
    }
}

#[test]
fn ansi_wrapper_failure_does_not_touch_outputs() {
    let host = backend(NodeKind::Other, Err(EIO), vec![]);
    let mut name = [7; 4];
    let mut version = [8; 4];
    assert_eq!(
        cap_get_driver_description_a(&host, 0, &mut name, 4, &mut version, 4),
        Err(DeviceError::NotCharacterDevice)
    );
    assert_eq!(name, [7; 4]);
    assert_eq!(version, [8; 4]);
}

#[test]
fn ansi_conversion_counts_terminator_and_supports_size_query() {
    let mut dst = [0xff; 4];
    assert_eq!(wide_to_ansi(&[65, 66, 0, 67], &mut dst, 4), Ok(3));
    assert_eq!(dst, [65, 66, 0, 0xff]);
    assert_eq!(wide_to_ansi(&[65, 66, 0], &mut dst, 0), Ok(3));
    assert_eq!(dst, [65, 66, 0, 0xff]);
    assert_eq!(wide_to_ansi(&[65, 66, 0], &mut [], 0), Ok(3));
    assert_eq!(wide_to_ansi(&[65, 66], &mut dst, 4), Ok(2));
}

#[test]
fn ansi_conversion_short_output_retains_partial_copy_without_nul() {
    let mut dst = [0xff; 4];
    assert_eq!(
        wide_to_ansi(&[65, 66, 67, 68, 0], &mut dst, 2),
        Err(WideToAnsiError::InsufficientBuffer)
    );
    assert_eq!(dst, [65, 66, 0xff, 0xff]);
    assert_eq!(
        wide_to_ansi(&[65, 66, 67, 68, 0], &mut dst, 100),
        Err(WideToAnsiError::InsufficientBuffer)
    );
    assert_eq!(dst, [65, 66, 67, 68]);
}

#[test]
fn ansi_conversion_invalid_or_non_ascii_input_does_not_write() {
    let mut dst = [0xff; 4];
    assert_eq!(
        wide_to_ansi(&[], &mut dst, 4),
        Err(WideToAnsiError::InvalidParameter)
    );
    assert_eq!(
        wide_to_ansi(&[65, 0], &mut dst, -1),
        Err(WideToAnsiError::InvalidParameter)
    );
    assert_eq!(
        wide_to_ansi(&[65, 0xe9, 0], &mut dst, 4),
        Err(WideToAnsiError::NonAscii)
    );
    assert_eq!(dst, [0xff; 4]);
}
