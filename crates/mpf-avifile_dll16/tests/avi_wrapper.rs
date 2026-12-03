use mpf_avifile_dll16::*;
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct SelectorLog {
    freed: RefCell<Vec<u16>>,
    counts: RefCell<Vec<u16>>,
    backend_pos: Cell<Option<i32>>,
    closed: Cell<Option<u8>>,
}

fn open_frame(
    backend: Option<u8>,
    allocate_ok: bool,
    log: &SelectorLog,
) -> Option<FrameHandle<u8>> {
    FrameHandle::open(
        backend,
        || allocate_ok,
        |backend| log.closed.set(Some(backend)),
    )
}

fn request_frame(
    handle: Option<&mut FrameHandle<u8>>,
    pos: i32,
    frame: Option<BitmapFrame>,
    allocated: u16,
    log: &SelectorLog,
) -> Option<SegmentedPointer> {
    get_frame_16(
        handle,
        pos,
        |_, position| {
            log.backend_pos.set(Some(position));
            frame
        },
        |selector| log.freed.borrow_mut().push(selector),
        |count| {
            log.counts.borrow_mut().push(count);
            allocated
        },
    )
}

fn close_frame(handle: Option<FrameHandle<u8>>, hr: u32, log: &SelectorLog) -> u32 {
    close_frame_16(
        handle,
        |backend| {
            log.closed.set(Some(backend));
            hr
        },
        |selector| log.freed.borrow_mut().push(selector),
    )
}

#[test]
fn stream_info_layouts_and_size_guard_match_wine_structs() {
    assert_eq!(core::mem::size_of::<AviStreamInfo16>(), 132);
    assert_eq!(core::mem::size_of::<AviStreamInfoA>(), 140);
    assert!(stream_info_size_is_valid(-1));
    assert!(!stream_info_size_is_valid(131));
    assert!(stream_info_size_is_valid(132));
    assert!(stream_info_size_is_valid(4096));
}

#[test]
fn create_stream_conversion_copies_fields_sign_extends_rect_and_c_string() {
    let mut source = AviStreamInfo16 {
        fcc_type: 0x7364_6976,
        fcc_handler: 0x3030_3031,
        flags: 0x1234_5678,
        caps: 0x8765_4321,
        priority: 0x1122,
        language: 0x3344,
        scale: 5,
        rate: 30,
        start: 7,
        length: 99,
        initial_frames: 2,
        suggested_buffer_size: 4096,
        quality: u32::MAX,
        sample_size: 4,
        frame: Rect16 {
            left: -1,
            top: i16::MIN,
            right: 320,
            bottom: 240,
        },
        edit_count: 8,
        format_change_count: 9,
        name: [0; 64],
    };
    source.name[..5].copy_from_slice(b"video");
    source.name[5] = 0;
    source.name[6] = b'x';

    let converted = stream_info_16_to_a(Some(&source)).unwrap();
    assert_eq!(converted.fcc_type, source.fcc_type);
    assert_eq!(converted.fcc_handler, source.fcc_handler);
    assert_eq!(converted.flags, source.flags);
    assert_eq!(converted.caps, source.caps);
    assert_eq!((converted.priority, converted.language), (0x1122, 0x3344));
    assert_eq!((converted.scale, converted.rate), (5, 30));
    assert_eq!((converted.start, converted.length), (7, 99));
    assert_eq!(
        converted.frame,
        Rect32 {
            left: -1,
            top: -32768,
            right: 320,
            bottom: 240
        }
    );
    assert_eq!(converted.edit_count, 8);
    assert_eq!(converted.format_change_count, 9);
    assert_eq!(&converted.name[..7], b"video\0\0");
    assert_eq!(stream_info_16_to_a(None), None);
}

#[test]
fn file_create_stream_null_input_forwards_null_to_ansi_create() {
    // Wine main.c AVIFileCreateStream16: a NULL AVISTREAMINFO16 is passed to AVIFileCreateStreamA as NULL.
    let seen = Cell::new(None);
    let hr = file_create_stream_16(None, |info| {
        seen.set(Some(info.copied()));
        0x8004_4003
    });
    assert_eq!(hr, 0x8004_4003);
    assert_eq!(seen.get(), Some(None));
}

#[test]
fn file_create_stream_forwards_converted_info_and_returns_backend_result() {
    // Wine main.c AVIFileCreateStream16: field conversion happens before AVIFileCreateStreamA.
    let mut source = AviStreamInfo16 {
        fcc_type: 0x7364_6976,
        scale: 5,
        rate: 30,
        frame: Rect16 {
            left: -2,
            top: 1,
            right: 320,
            bottom: 240,
        },
        ..AviStreamInfo16::default()
    };
    source.name[..4].copy_from_slice(b"clip");

    let seen = Cell::new(None);
    let hr = file_create_stream_16(Some(&source), |info| {
        seen.set(Some(info.copied()));
        S_OK
    });
    assert_eq!(hr, S_OK);
    assert_eq!(seen.get(), stream_info_16_to_a(Some(&source)).map(Some));
    let forwarded = seen.get().flatten().unwrap();
    assert_eq!(forwarded.fcc_type, 0x7364_6976);
    assert_eq!((forwarded.scale, forwarded.rate), (5, 30));
    assert_eq!(forwarded.frame.left, -2);
    assert_eq!(&forwarded.name[..5], b"clip\0");
}

#[test]
fn unterminated_stream_names_are_bounded_and_terminated() {
    let mut input = AviStreamInfo16::default();
    input.name.fill(b'x');

    let converted = stream_info_16_to_a(Some(&input)).unwrap();
    assert_eq!(&converted.name[..63], &[b'x'; 63]);
    assert_eq!(converted.name[63], 0);

    let mut output = AviStreamInfoA::default();
    output.name.fill(b'y');
    let converted = stream_info_a_to_16(&output);
    assert_eq!(&converted.name[..63], &[b'y'; 63]);
    assert_eq!(converted.name[63], 0);

    let mut boundary_input = AviStreamInfo16::default();
    boundary_input.name[..63].fill(b'z');
    let converted = stream_info_16_to_a(Some(&boundary_input)).unwrap();
    assert_eq!(&converted.name[..63], &[b'z'; 63]);
    assert_eq!(converted.name[63], 0);

    let mut boundary_output = AviStreamInfoA::default();
    boundary_output.name[..63].fill(b'w');
    let converted = stream_info_a_to_16(&boundary_output);
    assert_eq!(&converted.name[..63], &[b'w'; 63]);
    assert_eq!(converted.name[63], 0);
}

#[test]
fn stream_info_output_narrows_rect_and_reproduces_hresult_guard() {
    let source = AviStreamInfoA {
        frame: Rect32 {
            left: 0x1_ffff,
            top: -0x1_8001,
            right: 640,
            bottom: 480,
        },
        name: {
            let mut name = [0; 64];
            name[..4].copy_from_slice(b"test");
            name
        },
        ..AviStreamInfoA::default()
    };
    assert_eq!(AVIERR_BADSIZE, 0x8004_406b);
    assert!(!stream_info_size_is_valid(131));

    let result = stream_info_a_to_16(&source);
    assert_eq!(
        result.frame,
        Rect16 {
            left: -1,
            top: 32767,
            right: 640,
            bottom: 480
        }
    );
    assert_eq!(&result.name[..5], b"test\0");
}

#[test]
fn stream_info_wrapper_matches_null_bad_size_and_hresult_branches() {
    let backend_calls = Cell::new((0, false, 0));
    let backend_result = Cell::new(0x8004_406b);
    let backend_length = Cell::new(0);
    let call_ansi = |output: Option<&mut AviStreamInfoA>, size| {
        let (calls, _, _) = backend_calls.get();
        backend_calls.set((calls + 1, output.is_some(), size));
        if let Some(info) = output {
            info.fcc_type = 0x7364_6976;
            info.length = backend_length.get();
            info.suggested_buffer_size = 8192;
            info.frame = Rect32 {
                left: -123,
                top: 3,
                right: 640,
                bottom: 480,
            };
            info.name[..4].copy_from_slice(b"clip");
        }
        backend_result.get()
    };
    let null_result = stream_info_16(17, None, call_ansi);
    assert_eq!(null_result, 0x8004_406b);
    assert_eq!(backend_calls.get(), (1, false, 17));

    let mut output = AviStreamInfo16 {
        length: 0xfeed,
        ..AviStreamInfo16::default()
    };
    let unchanged = output;
    let bad_size_result = stream_info_16(131, Some(&mut output), |output, size| {
        call_ansi(output, size)
    });
    assert_eq!(bad_size_result, AVIERR_BADSIZE);
    assert_eq!(backend_calls.get(), (1, false, 17));
    assert_eq!(output, unchanged);

    backend_result.set(1);
    backend_length.set(42);
    let success = stream_info_16(132, Some(&mut output), |output, size| {
        call_ansi(output, size)
    });
    assert_eq!(success, 1);
    assert_eq!(output.fcc_type, 0x7364_6976);
    assert_eq!(output.length, 42);
    assert_eq!(output.suggested_buffer_size, 8192);
    assert_eq!(output.frame.left, -123);
    assert_eq!(output.frame.top, 3);
    assert_eq!(&output.name[..5], b"clip\0");

    let unchanged = output;
    backend_result.set(0x8004_4003);
    backend_length.set(7);
    let failure = stream_info_16(132, Some(&mut output), |output, size| {
        call_ansi(output, size)
    });
    assert_eq!(failure, 0x8004_4003);
    assert_eq!(output, unchanged);
}

#[test]
fn stream_info_negative_size_passes_unsigned_guard_like_wine() {
    let calls = Cell::new(None);
    let call_ansi = |output: Option<&mut AviStreamInfoA>, size| {
        calls.set(Some((output.is_some(), size)));
        S_OK
    };
    let mut output = AviStreamInfo16::default();
    assert_eq!(stream_info_16(-1, Some(&mut output), call_ansi), S_OK);
    assert_eq!(calls.get(), Some((true, 140)));
}

#[test]
fn frame_mapping_caches_replaces_and_frees_selector_arrays() {
    let mut wrapper = FrameWrapper::default();
    let freed = RefCell::new(Vec::new());
    let mut free_selector = |selector: u16| freed.borrow_mut().push(selector);
    let allocation = Cell::new((2, 0x20));
    let allocation_calls = Cell::new(0);
    let mut allocate = |count: u16| {
        let (expected_count, selector) = allocation.get();
        assert_eq!(count, expected_count);
        allocation_calls.set(allocation_calls.get() + 1);
        selector
    };
    let first = wrapper.map(0x1000_0000, 0x1_0001, &mut free_selector, &mut allocate);
    assert_eq!(
        first,
        Some(SegmentedPointer {
            selector: 0x20,
            offset: 0
        })
    );
    assert_eq!(first.unwrap().raw(), 0x0020_0000);
    assert_eq!(
        wrapper.segment(0),
        Some(FrameSegment {
            selector: 0x20,
            linear_base: 0x1000_0000,
            limit: 0x1_0000
        })
    );
    assert_eq!(
        wrapper.segment(1),
        Some(FrameSegment {
            selector: 0x28,
            linear_base: 0x1001_0000,
            limit: 0
        })
    );
    assert_eq!(wrapper.segment(2), None);

    let cached = wrapper.map(0x1000_0000, 0x1_0001, &mut free_selector, &mut allocate);
    assert_eq!(cached, first);
    assert_eq!(allocation_calls.get(), 1);
    assert!(freed.borrow().is_empty());

    allocation.set((1, 0x30));
    let changed_size = wrapper.map(0x1000_0000, 0x1_0000, &mut free_selector, &mut allocate);
    assert_eq!(freed.borrow().as_slice(), &[0x20, 0x28]);
    assert_eq!(allocation_calls.get(), 2);
    assert_eq!(changed_size.unwrap().selector, 0x30);
    assert_eq!(wrapper.buffer(), (0x1000_0000, 0x1_0000));

    allocation.set((1, 0x40));
    let changed = wrapper.map(0x2000_0000, 3, &mut free_selector, &mut allocate);
    assert_eq!(freed.borrow().as_slice(), &[0x20, 0x28, 0x30]);
    assert_eq!(allocation_calls.get(), 3);
    assert_eq!(changed.unwrap().selector, 0x40);
    assert_eq!(wrapper.segment(0).unwrap().limit, 2);

    wrapper.free(&mut free_selector);
    assert_eq!(freed.borrow().as_slice(), &[0x20, 0x28, 0x30, 0x40]);
    assert_eq!(wrapper.selector(), 0);
    wrapper.free(&mut free_selector);
    assert_eq!(freed.borrow().as_slice(), &[0x20, 0x28, 0x30, 0x40]);
}

#[test]
fn frame_open_matches_backend_and_wrapper_allocation_branches() {
    // Wine main.c AVIStreamGetFrameOpen16: a NULL backend result returns NULL before wrapper allocation.
    let log = SelectorLog::default();
    assert!(open_frame(None, true, &log).is_none());
    assert_eq!(log.closed.get(), None);

    // Wine main.c AVIStreamGetFrameOpen16: failed HeapAlloc closes the backend and returns NULL.
    assert!(open_frame(Some(3), false, &log).is_none());
    assert_eq!(log.closed.get(), Some(3));

    assert!(open_frame(Some(7), true, &log).is_some());
}

#[test]
fn get_frame_16_null_handle_returns_zero_without_backend_access() {
    // Wine main.c AVIStreamGetFrame16: a NULL PGETFRAME returns 0 before the wrapper is used.
    let log = SelectorLog::default();
    assert_eq!(request_frame(None, 7, None, 0, &log), None);
    assert_eq!(log.backend_pos.get(), None);
    assert!(log.counts.borrow().is_empty());
}

#[test]
fn get_frame_16_maps_caches_and_replaces_frames() {
    let log = SelectorLog::default();
    let mut handle = open_frame(Some(0), true, &log).unwrap();
    let frame = BitmapFrame {
        ptr: 0x1000,
        bi_size: 40,
        bi_size_image: 0x100,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 42, Some(frame), 0x20, &log),
        Some(SegmentedPointer {
            selector: 0x20,
            offset: 0
        })
    );
    assert_eq!(log.backend_pos.get(), Some(42));
    assert_eq!(log.counts.borrow().as_slice(), &[1]);

    assert_eq!(
        request_frame(Some(&mut handle), 43, Some(frame), 0x30, &log)
            .map(|pointer| pointer.selector),
        Some(0x20)
    );
    let changed = BitmapFrame {
        ptr: 0x2000,
        bi_size: 40,
        bi_size_image: 0,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 44, Some(changed), 0x40, &log)
            .map(|pointer| pointer.selector),
        Some(0x40)
    );
    assert_eq!(log.freed.borrow().as_slice(), &[0x20]);
    assert_eq!(log.counts.borrow().as_slice(), &[1, 1]);
}

#[test]
fn get_frame_16_missing_frame_keeps_cache_and_allocation_failure_returns_zero() {
    let log = SelectorLog::default();
    let mut handle = open_frame(Some(0), true, &log).unwrap();
    let frame = BitmapFrame {
        ptr: 0x3000,
        bi_size: 40,
        bi_size_image: 16,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 1, Some(frame), 0x40, &log)
            .map(|pointer| pointer.selector),
        Some(0x40)
    );
    assert_eq!(request_frame(Some(&mut handle), 2, None, 0, &log), None);
    assert!(log.freed.borrow().is_empty());
    assert_eq!(log.counts.borrow().as_slice(), &[1]);
    assert_eq!(
        request_frame(Some(&mut handle), 3, Some(frame), 0, &log).map(|pointer| pointer.selector),
        Some(0x40)
    );
    assert_eq!(log.counts.borrow().as_slice(), &[1]);

    let replacement = BitmapFrame {
        ptr: 0x4000,
        bi_size: 1,
        bi_size_image: 0,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 4, Some(replacement), 0, &log),
        None
    );
    assert_eq!(log.freed.borrow().as_slice(), &[0x40]);
    assert_eq!(log.counts.borrow().as_slice(), &[1, 1]);
}

#[test]
fn frame_size_uses_wrapping_dword_addition() {
    let log = SelectorLog::default();
    let mut handle = open_frame(Some(0), true, &log).unwrap();
    let wrapped = BitmapFrame {
        ptr: 0x2000,
        bi_size: u32::MAX,
        bi_size_image: 2,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 0, Some(wrapped), 0x30, &log)
            .map(|pointer| pointer.selector),
        Some(0x30)
    );
    assert_eq!(log.counts.borrow().as_slice(), &[1]);
}

#[test]
fn close_frame_16_null_handle_returns_s_ok_without_side_effects() {
    // Wine main.c AVIStreamGetFrameClose16: a NULL PGETFRAME returns S_OK without closing anything.
    let log = SelectorLog::default();
    assert_eq!(close_frame(None, S_OK, &log), S_OK);
    assert_eq!(log.closed.get(), None);
    assert!(log.freed.borrow().is_empty());
}

#[test]
fn close_frame_16_returns_backend_result_and_frees_selectors() {
    let log = SelectorLog::default();
    let mut handle = open_frame(Some(5), true, &log).unwrap();
    let frame = BitmapFrame {
        ptr: 0x4000,
        bi_size: 40,
        bi_size_image: 0x2_0000,
    };
    assert_eq!(
        request_frame(Some(&mut handle), 0, Some(frame), 0x50, &log)
            .unwrap()
            .selector,
        0x50
    );
    assert_eq!(close_frame(Some(handle), 0x8004_4003, &log), 0x8004_4003);
    assert_eq!(log.closed.get(), Some(5));
    assert_eq!(log.freed.borrow().as_slice(), &[0x50, 0x58, 0x60]);
}

#[test]
fn frame_mapping_failure_zero_size_and_selector_wrap_match_word_arithmetic() {
    let mut wrapper = FrameWrapper::default();
    let mut ignored = |_: u16| {};
    let mut allocate = |count: u16| {
        assert_eq!(count, 1);
        0
    };
    assert_eq!(wrapper.map(7, 1, &mut ignored, &mut allocate), None);
    assert_eq!(wrapper.buffer(), (7, 1));
    assert_eq!(wrapper.selector_count(), 1);
    assert_eq!(wrapper.segment(0), None);

    let mut allocate = |_: u16| 0x48;
    assert_eq!(
        wrapper.map(7, 1, &mut ignored, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x48,
            offset: 0
        })
    );
    assert_eq!(
        wrapper.map(7, 1, &mut ignored, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x48,
            offset: 0
        })
    );
    assert_eq!(
        wrapper.map(7, 0, &mut ignored, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x48,
            offset: 0
        })
    );
    assert_eq!(wrapper.segment(0), None);

    let mut wrapping = FrameWrapper::default();
    let mut wrap_allocate = |_: u16| 0xfffc;
    assert!(wrapping
        .map(0, 0x1_0001, &mut ignored, &mut wrap_allocate)
        .is_some());
    assert_eq!(wrapping.segment(1).unwrap().selector, 4);
    wrapper.free(&mut ignored);
    wrapping.free(&mut ignored);
    assert_eq!(wrapper.selector(), 0);
    assert_eq!(wrapping.selector(), 0);
}
