use super::*;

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
    let backend_calls = core::cell::Cell::new((0, false, 0));
    let backend_result = core::cell::Cell::new(0x8004_406b);
    let backend_length = core::cell::Cell::new(0);
    let mut call_ansi = |output: Option<&mut AviStreamInfoA>, size| {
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
    let null_result = stream_info_16(17, None, &mut call_ansi);
    assert_eq!(null_result, 0x8004_406b);
    assert_eq!(backend_calls.get(), (1, false, 17));

    let mut output = AviStreamInfo16 {
        length: 0xfeed,
        ..AviStreamInfo16::default()
    };
    let unchanged = output;
    let bad_size_result = stream_info_16(131, Some(&mut output), &mut call_ansi);
    assert_eq!(bad_size_result, AVIERR_BADSIZE);
    assert_eq!(backend_calls.get(), (1, false, 17));
    assert_eq!(output, unchanged);

    backend_result.set(1);
    backend_length.set(42);
    let success = stream_info_16(132, Some(&mut output), &mut call_ansi);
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
    let failure = stream_info_16(132, Some(&mut output), &mut call_ansi);
    assert_eq!(failure, 0x8004_4003);
    assert_eq!(output, unchanged);
}

#[test]
fn stream_info_negative_size_passes_unsigned_guard_like_wine() {
    let calls = core::cell::Cell::new(None);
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
    let freed = core::cell::RefCell::new(Vec::new());
    let mut free_selector = |selector| freed.borrow_mut().push(selector);
    let allocation = core::cell::Cell::new((2, 0x20));
    let allocation_calls = core::cell::Cell::new(0);
    let mut allocate = |count| {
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
fn frame_open_without_backend_yields_no_handle() {
    assert!(FrameHandle::<u8>::open(None).is_none());
    assert!(FrameHandle::open(Some(7u8)).is_some());
}

#[test]
fn frame_get_frame_forwards_position_and_maps_header_plus_image_size() {
    let mut handle = FrameHandle::open(Some(0u8)).unwrap();
    let seen = core::cell::Cell::new(None);
    let freed = core::cell::RefCell::new(Vec::new());
    let pointer = handle.get_frame(
        42,
        |backend, pos| {
            seen.set(Some((*backend, pos)));
            Some(BitmapFrame {
                ptr: 0x1000,
                bi_size: 40,
                bi_size_image: 0x100,
            })
        },
        |selector| freed.borrow_mut().push(selector),
        |count| {
            assert_eq!(count, 1, "a 296-byte frame needs one selector");
            0x20
        },
    );
    assert_eq!(seen.get(), Some((0, 42)));
    assert_eq!(
        pointer,
        Some(SegmentedPointer {
            selector: 0x20,
            offset: 0
        })
    );
    assert_eq!(handle.close(|_| S_OK, |s| freed.borrow_mut().push(s)), S_OK);
    assert_eq!(freed.borrow().as_slice(), &[0x20]);
}

#[test]
fn frame_size_sums_header_and_image_with_dword_wrap() {
    let mut handle = FrameHandle::open(Some(())).unwrap();
    let pointer = handle.get_frame(
        0,
        |_, _| {
            Some(BitmapFrame {
                ptr: 0x2000,
                bi_size: u32::MAX,
                bi_size_image: 2,
            })
        },
        |_| {},
        |count| {
            assert_eq!(count, 1, "wrapped size 1 needs one selector");
            0x30
        },
    );
    assert_eq!(pointer.map(|p| p.selector), Some(0x30));
}

#[test]
fn frame_get_frame_none_keeps_cached_selectors_and_skips_allocation() {
    let mut handle = FrameHandle::open(Some(())).unwrap();
    let freed = core::cell::RefCell::new(Vec::new());
    let frame = BitmapFrame {
        ptr: 0x3000,
        bi_size: 40,
        bi_size_image: 16,
    };
    let first = handle.get_frame(
        1,
        |_, _| Some(frame),
        |s| freed.borrow_mut().push(s),
        |_| 0x40,
    );
    assert_eq!(first.map(|p| p.selector), Some(0x40));

    let missing = handle.get_frame(
        2,
        |_, _| None,
        |s| freed.borrow_mut().push(s),
        |_| panic!("allocation must not run when the backend returns no frame"),
    );
    assert_eq!(missing, None);
    assert!(freed.borrow().is_empty());

    let cached = handle.get_frame(
        3,
        |_, _| Some(frame),
        |s| freed.borrow_mut().push(s),
        |_| panic!("an unchanged frame must reuse its selector"),
    );
    assert_eq!(cached.map(|p| p.selector), Some(0x40));
}

#[test]
fn frame_close_returns_backend_result_and_frees_selectors_on_failure() {
    let mut handle = FrameHandle::open(Some(5u8)).unwrap();
    let freed = core::cell::RefCell::new(Vec::new());
    handle.get_frame(
        0,
        |_, _| {
            Some(BitmapFrame {
                ptr: 0x4000,
                bi_size: 40,
                bi_size_image: 0x2_0000,
            })
        },
        |s| freed.borrow_mut().push(s),
        |count| {
            assert_eq!(count, 3);
            0x50
        },
    );
    let hr = handle.close(
        |backend| {
            assert_eq!(backend, 5, "the backend handle must be closed");
            0x8004_4003
        },
        |s| freed.borrow_mut().push(s),
    );
    assert_eq!(hr, 0x8004_4003);
    assert_eq!(freed.borrow().as_slice(), &[0x50, 0x58, 0x60]);
}

#[test]
fn frame_close_without_mapping_frees_nothing() {
    let handle = FrameHandle::open(Some(())).unwrap();
    let freed = core::cell::RefCell::new(Vec::new());
    assert_eq!(handle.close(|_| S_OK, |s| freed.borrow_mut().push(s)), S_OK);
    assert!(freed.borrow().is_empty());
}

#[test]
fn frame_mapping_failure_and_zero_size_follow_c_word_arithmetic() {
    let mut wrapper = FrameWrapper::default();
    let allocation = core::cell::Cell::new((1, 0));
    let mut allocate = |count| {
        let (expected_count, selector) = allocation.get();
        assert_eq!(count, expected_count);
        selector
    };
    assert_eq!(wrapper.map(7, 1, core::mem::drop, &mut allocate), None);
    assert_eq!(wrapper.buffer(), (7, 1));
    assert_eq!(wrapper.selector_count(), 1);
    assert_eq!(wrapper.segment(0), None);

    allocation.set((1, 0x48));
    assert_eq!(
        wrapper.map(7, 1, core::mem::drop, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x48,
            offset: 0
        })
    );
    assert_eq!(
        wrapper.map(7, 1, core::mem::drop, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x48,
            offset: 0
        })
    );
    allocation.set((0, 0x50));
    assert_eq!(
        wrapper.map(7, 0, core::mem::drop, &mut allocate),
        Some(SegmentedPointer {
            selector: 0x50,
            offset: 0
        })
    );
    assert_eq!(wrapper.segment(0), None);

    wrapper.free(core::mem::drop);
    assert_eq!(wrapper.selector(), 0);
}
