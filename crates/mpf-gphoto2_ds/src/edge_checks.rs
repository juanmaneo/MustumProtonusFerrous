use super::*;

#[test]
fn failed_backend_open_does_not_enter_open_state() {
    let mut source = Gphoto2DataSource::new();
    let mut data = Data::IdentityOpen {
        app: Identity::default(),
        source: Identity::default(),
        backend_open_succeeded: false,
    };

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, MSG_OPENDS, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.current_state, STATE_CLOSED);
}

#[test]
fn enabling_ui_with_rejected_camera_dialog_requests_source_close() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    let mut data = Data::UserInterface(UserInterface {
        show_ui: true,
        camera_ui_accepted: false,
        file_count: 1,
    });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_USERINTERFACE, MSG_ENABLEDS, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_ENABLED);
    assert_eq!(source.notifications, [Notification::CloseSourceRequested]);
}

#[test]
fn transfer_ready_event_is_a_sequence_error_outside_enabled_state() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    let mut data = Data::Event(TwainEvent {
        message: MSG_XFERREADY,
    });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_EVENT, MSG_PROCESSEVENT, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    assert_eq!(
        data,
        Data::Event(TwainEvent {
            message: MSG_XFERREADY
        })
    );
}

#[test]
fn unsupported_image_triplet_sets_bad_protocol_without_touching_image_state() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    let mut data = Data::None;

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEINFO, MSG_SET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_BADPROTOCOL);
    assert!(!source.image_session.is_loaded());
}

#[test]
fn image_info_requires_transfer_state_and_decoded_external_input() {
    let mut source = Gphoto2DataSource::new();
    let mut data = Data::ImageInfo {
        decoded_image: None,
        result: None,
    };

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEINFO, MSG_GET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);

    source.state.current_state = STATE_TRANSFER_READY;
    source.state.condition_code = TWCC_SUCCESS;
    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEINFO, MSG_GET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);
}

#[test]
fn decoded_image_rejects_empty_dimensions_and_short_scanline_storage() {
    assert!(DecodedImage::new(0, 1, 3, vec![]).is_none());
    assert!(DecodedImage::new(1, 0, 3, vec![]).is_none());
    assert!(DecodedImage::new(1, 1, 0, vec![]).is_none());
    assert!(DecodedImage::new(1, 1, 3, vec![1, 2]).is_none());
    assert!(DecodedImage::new(u32::MAX, u32::MAX, 3, vec![]).is_none());

    let padded = DecodedImage::new(1, 1, 3, vec![1, 2, 3, 0xff]).unwrap();
    assert_eq!(padded.pixels, [1, 2, 3, 0xff]);
}

#[test]
fn native_transfer_requires_an_selected_camera_photo() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    let image = DecodedImage::new(1, 1, 3, vec![1, 2, 3]).unwrap();
    let mut data = Data::ImageNativeTransfer {
        decoded_image: Some(image),
        result: None,
    };

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGENATIVEXFER, MSG_GET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    assert!(source.image_session.image.is_none());
}

#[test]
fn exact_memory_row_size_does_not_advance_scanline() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    source.download_flags = vec![true];
    let image = DecodedImage::new(1, 1, 3, vec![1, 2, 3]).unwrap();
    let mut data = Data::ImageMemoryTransfer {
        decoded_image: Some(image),
        buffer: vec![0xaa; 3],
        result: None,
    };

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEMEMXFER, MSG_GET, &mut data),
        TWRC_SUCCESS
    );
    assert!(matches!(
        data,
        Data::ImageMemoryTransfer {
            buffer,
            result: Some(result),
            ..
        } if result.rows == 0 && buffer == [0, 0, 0]
    ));
    assert_eq!(source.image_session.scanline, 0);
}

#[test]
fn dispatch_preserves_condition_for_known_stubs_but_marks_unknown_protocols() {
    let mut source = Gphoto2DataSource::new();
    source.state.condition_code = TWCC_SEQERROR;

    for dat in [
        DAT_CUSTOMDSDATA,
        DAT_FILESYSTEM,
        DAT_PASSTHRU,
        DAT_SETUPFILEXFER,
        DAT_XFERGROUP,
    ] {
        let mut data = Data::None;
        assert_eq!(
            source.dispatch(DG_CONTROL, dat, MSG_GET, &mut data),
            TWRC_FAILURE
        );
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    }

    let mut data = Data::None;
    assert_eq!(
        source.dispatch(DG_AUDIO, DAT_NULL, MSG_GET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_BADPROTOCOL);
    source.state.condition_code = TWCC_SEQERROR;
    assert_eq!(
        source.dispatch(0xffff, DAT_NULL, MSG_GET, &mut data),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_BADPROTOCOL);
}

#[test]
fn capability_dispatch_gates_state_and_applies_set_output_to_source() {
    let mut source = Gphoto2DataSource::new();
    let mut set = Data::Capability(CapabilityInput::new(
        capability::ICAP_PIXELTYPE,
        CapabilityAction::Set,
        Container::OneValue {
            item_type: capability::TWTY_UINT16,
            item: 1,
        },
    ));
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_SET, &mut set),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);

    source.state.current_state = STATE_OPEN;
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_SET, &mut set),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.pixel_type, 1);

    let mut unsupported = Data::Capability(CapabilityInput::new(
        0x1022,
        CapabilityAction::Get,
        Container::None,
    ));
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_GET, &mut unsupported),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_CAPUNSUPPORTED);

    let mut query = Data::None;
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_QUERYSUPPORT, &mut query),
        TWRC_FAILURE
    );
}

#[test]
fn pending_transfer_reset_and_underflow_follow_twain_source_order() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    source.state.download_count = 3;
    let mut reset = Data::PendingTransfers(PendingTransfers { count: 88 });
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, MSG_RESET, &mut reset),
        TWRC_SUCCESS
    );
    assert_eq!(reset, Data::PendingTransfers(PendingTransfers { count: 0 }));
    assert_eq!(source.state.current_state, STATE_ENABLED);
    assert_eq!(source.state.download_count, 3);

    source.state.current_state = STATE_TRANSFER_READY;
    source.state.download_count = 0;
    let mut end = Data::PendingTransfers(PendingTransfers::default());
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, MSG_ENDXFER, &mut end),
        TWRC_SUCCESS
    );
    assert_eq!(
        end,
        Data::PendingTransfers(PendingTransfers { count: u16::MAX })
    );
    assert_eq!(source.state.download_count, u32::MAX);
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);
}

#[test]
fn setup_entrypoint_and_disable_paths_validate_triplets() {
    let mut source = Gphoto2DataSource::new();
    let mut setup = Data::SetupMemXfer(SetupMemXfer::default());
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_SETUPMEMXFER, MSG_GET, &mut setup),
        TWRC_SUCCESS
    );
    assert_eq!(
        setup,
        Data::SetupMemXfer(SetupMemXfer {
            min_buf_size: 20_000,
            max_buf_size: 80_000,
            preferred: 40_000,
        })
    );

    let mut entry = Data::EntryPoint;
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_ENTRYPOINT, MSG_SET, &mut entry),
        TWRC_SUCCESS
    );
    assert!(source.state.dsm_entry_installed);
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_ENTRYPOINT, MSG_GET, &mut entry),
        TWRC_FAILURE
    );

    source.state.current_state = STATE_OPEN;
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_DISABLEDS,
            &mut Data::None
        ),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);

    source.state.current_state = STATE_ENABLED;
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_DISABLEDS,
            &mut Data::None
        ),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_OPEN);
}

#[test]
fn pending_get_and_transfer_ready_selection_cover_empty_and_nonempty_lists() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    source.state.download_count = 7;
    let mut pending = Data::PendingTransfers(PendingTransfers { count: 99 });
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, MSG_GET, &mut pending),
        TWRC_SUCCESS
    );
    assert_eq!(
        pending,
        Data::PendingTransfers(PendingTransfers { count: 7 })
    );

    source.state.file_count = 2;
    source.download_flags = vec![false, false];
    assert!(source.select_all_files());
    assert_eq!(source.download_flags, [true, true]);
    assert_eq!(source.state.download_count, 2);

    source.state.file_count = 0;
    source.download_flags.clear();
    assert!(!source.select_all_files());
    assert!(source.download_flags.is_empty());
    assert_eq!(source.state.download_count, 0);
}

#[test]
fn control_dispatch_rejects_bad_payloads_and_preserves_stub_conditions() {
    let mut source = Gphoto2DataSource::new();

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, MSG_OPENDS, &mut Data::None),
        TWRC_FAILURE
    );
    assert_eq!(source.state.current_state, STATE_CLOSED);
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, MSG_CLOSEDS, &mut Data::None),
        TWRC_SUCCESS
    );
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, MSG_GET, &mut Data::None),
        TWRC_SUCCESS
    );

    source.state.condition_code = TWCC_BADVALUE;
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_EVENT, MSG_GET, &mut Data::None),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_BADVALUE);
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_EVENT, MSG_PROCESSEVENT, &mut Data::None),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_BADVALUE);

    source.state.current_state = STATE_OPEN;
    source.state.condition_code = TWCC_SEQERROR;
    for (dat, msg) in [
        (DAT_SETUPMEMXFER, MSG_SET),
        (DAT_STATUS, MSG_SET),
        (DAT_PENDINGXFERS, MSG_GET),
    ] {
        assert_eq!(
            source.dispatch(DG_CONTROL, dat, msg, &mut Data::None),
            TWRC_FAILURE
        );
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    }

    source.state.current_state = STATE_TRANSFER_READY;
    let mut pending = Data::PendingTransfers(PendingTransfers { count: 42 });
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, MSG_RESET, &mut pending),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_ENABLED);
}

#[test]
fn enable_ui_only_and_invalid_enable_keep_state_transitions_explicit() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_ENABLEDSUIONLY,
            &mut Data::None,
        ),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_ENABLED);

    source.state.current_state = STATE_OPEN;
    let mut invalid_enable = Data::UserInterface(UserInterface {
        show_ui: false,
        camera_ui_accepted: false,
        file_count: 2,
    });
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_ENABLEDS,
            &mut invalid_enable
        ),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);

    let mut rejected_state = Data::UserInterface(UserInterface {
        show_ui: false,
        camera_ui_accepted: false,
        file_count: 3,
    });
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_ENABLEDS,
            &mut rejected_state
        ),
        TWRC_FAILURE
    );
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    assert_eq!(source.state.file_count, 3);
    assert_eq!(source.download_flags, [false, false, false]);
}

#[test]
fn image_dispatch_loads_metadata_then_reuses_the_active_session() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    source.state.file_count = 1;
    source.download_flags = vec![true];
    let image = DecodedImage::new(1, 1, 3, vec![4, 5, 6]).unwrap();
    let mut first = Data::ImageInfo {
        decoded_image: Some(image),
        result: None,
    };

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEINFO, MSG_GET, &mut first),
        TWRC_SUCCESS
    );
    assert!(matches!(
        first,
        Data::ImageInfo {
            result: Some(info),
            decoded_image: None,
        } if (info.image_width, info.image_length) == (1, 1)
    ));
    assert!(source.image_session.is_loaded());
    assert_eq!(source.download_flags, [false]);

    source.state.current_state = STATE_TRANSFERRING;
    let mut second = Data::ImageInfo {
        decoded_image: None,
        result: None,
    };
    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEINFO, MSG_GET, &mut second),
        TWRC_SUCCESS
    );
    assert!(matches!(
        second,
        Data::ImageInfo {
            result: Some(_),
            ..
        }
    ));
    assert!(source.image_session.is_loaded());
}

#[test]
fn dispatch_remaining_control_and_ui_routes_keep_their_contracts() {
    let mut source = Gphoto2DataSource::new();
    source.state.condition_code = TWCC_BADVALUE;

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, 0xffff, &mut Data::None),
        TWRC_SUCCESS
    );

    let mut capability_get = Data::Capability(CapabilityInput::new(
        capability::CAP_XFERCOUNT,
        CapabilityAction::Get,
        Container::None,
    ));
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_GET, &mut capability_get),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);

    source.state.current_state = STATE_OPEN;
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_GET, &mut capability_get),
        TWRC_SUCCESS
    );
    assert!(matches!(
        capability_get,
        Data::Capability(CapabilityInput { output: None, .. })
    ));

    let mut unknown_capability = Data::Capability(CapabilityInput::new(
        0xfffe,
        CapabilityAction::Set,
        Container::None,
    ));
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, MSG_SET, &mut unknown_capability,),
        TWRC_FAILURE
    );
    assert_eq!(source.state.condition_code, 1);

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_CAPABILITY, 0xffff, &mut Data::None),
        TWRC_FAILURE
    );

    for (message, payload, state, expected_condition) in [
        (MSG_GET, Data::None, STATE_OPEN, TWCC_BADVALUE),
        (
            MSG_GET,
            Data::PendingTransfers(PendingTransfers::default()),
            STATE_CLOSED,
            TWCC_SEQERROR,
        ),
        (MSG_ENDXFER, Data::None, STATE_OPEN, TWCC_BADVALUE),
        (
            MSG_ENDXFER,
            Data::PendingTransfers(PendingTransfers::default()),
            STATE_OPEN,
            TWCC_SEQERROR,
        ),
        (MSG_RESET, Data::None, STATE_OPEN, TWCC_BADVALUE),
        (
            MSG_RESET,
            Data::PendingTransfers(PendingTransfers::default()),
            STATE_OPEN,
            TWCC_SEQERROR,
        ),
        (0xffff, Data::None, STATE_OPEN, TWCC_BADVALUE),
    ] {
        source.state.current_state = state;
        source.state.condition_code = TWCC_BADVALUE;
        let mut payload = payload;
        assert_eq!(
            source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, message, &mut payload),
            TWRC_FAILURE
        );
        assert_eq!(source.state.condition_code, expected_condition);
    }

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_SETUPMEMXFER, MSG_GET, &mut Data::None),
        TWRC_FAILURE
    );
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_SETUPMEMXFER,
            MSG_SET,
            &mut Data::SetupMemXfer(SetupMemXfer::default())
        ),
        TWRC_FAILURE
    );
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_STATUS, MSG_GET, &mut Data::None),
        TWRC_FAILURE
    );
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_STATUS,
            MSG_SET,
            &mut Data::Status(TwainStatus::default())
        ),
        TWRC_FAILURE
    );
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_NULL, MSG_GET, &mut Data::None),
        TWRC_FAILURE
    );

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_USERINTERFACE, MSG_ENABLEDS, &mut Data::None),
        TWRC_FAILURE
    );
    source.state.current_state = STATE_CLOSED;
    assert_eq!(
        source.dispatch(
            DG_CONTROL,
            DAT_USERINTERFACE,
            MSG_ENABLEDSUIONLY,
            &mut Data::None
        ),
        TWRC_FAILURE
    );
    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_USERINTERFACE, 0xffff, &mut Data::None),
        TWRC_FAILURE
    );
}

#[test]
fn image_dispatch_reuses_loaded_sessions_for_memory_and_native_transfer() {
    let image = DecodedImage::new(1, 1, 3, vec![1, 2, 3]).unwrap();
    let mut memory_source = Gphoto2DataSource::new();
    memory_source.state.current_state = STATE_TRANSFER_READY;
    memory_source.state.file_count = 1;
    memory_source.download_flags = vec![true];
    memory_source.image_session.image = Some(image.clone());
    memory_source.image_session.selected_index = Some(0);
    let mut memory = Data::ImageMemoryTransfer {
        decoded_image: None,
        buffer: vec![0; 4],
        result: None,
    };
    assert_eq!(
        memory_source.dispatch(DG_IMAGE, DAT_IMAGEMEMXFER, MSG_GET, &mut memory),
        TWRC_XFERDONE
    );
    assert!(matches!(
        memory,
        Data::ImageMemoryTransfer {
            decoded_image: None,
            result: Some(MemoryTransfer { rows: 1, .. }),
            ..
        }
    ));

    let mut native_source = Gphoto2DataSource::new();
    native_source.state.current_state = STATE_TRANSFER_READY;
    native_source.image_session.image = Some(image);
    let mut native = Data::ImageNativeTransfer {
        decoded_image: None,
        result: None,
    };
    assert_eq!(
        native_source.dispatch(DG_IMAGE, DAT_IMAGENATIVEXFER, MSG_GET, &mut native),
        TWRC_XFERDONE
    );
    assert!(matches!(
        native,
        Data::ImageNativeTransfer {
            decoded_image: None,
            result: Some(NativeDib { pixels, .. }),
        } if pixels == [3, 2, 1, 0]
    ));
}

#[test]
fn image_dispatch_handles_missing_selection_and_missing_decoded_input() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    let image = DecodedImage::new(1, 1, 3, vec![1, 2, 3]).unwrap();
    let mut memory = Data::ImageMemoryTransfer {
        decoded_image: Some(image),
        buffer: vec![0; 8],
        result: Some(MemoryTransfer {
            return_code: TWRC_SUCCESS,
            condition_code: TWCC_SUCCESS,
            compression: TWCP_NONE,
            bytes_per_row: 3,
            columns: 1,
            rows: 1,
            x_offset: 0,
            y_offset: 0,
            bytes_written: 3,
        }),
    };
    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEMEMXFER, MSG_GET, &mut memory),
        TWRC_FAILURE
    );
    assert!(matches!(
        memory,
        Data::ImageMemoryTransfer {
            decoded_image: None,
            result: None,
            ..
        }
    ));
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);

    source.state.current_state = STATE_TRANSFERRING;
    let mut empty_memory = Data::ImageMemoryTransfer {
        decoded_image: None,
        buffer: vec![0; 8],
        result: None,
    };
    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGEMEMXFER, MSG_GET, &mut empty_memory),
        TWRC_XFERDONE
    );
    assert!(matches!(
        empty_memory,
        Data::ImageMemoryTransfer {
            result: Some(MemoryTransfer {
                return_code: TWRC_XFERDONE,
                rows: 0,
                ..
            }),
            ..
        }
    ));

    source.state.current_state = STATE_TRANSFER_READY;
    let mut empty_native = Data::ImageNativeTransfer {
        decoded_image: None,
        result: None,
    };
    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGENATIVEXFER, MSG_GET, &mut empty_native),
        TWRC_FAILURE
    );
    assert!(matches!(
        empty_native,
        Data::ImageNativeTransfer {
            decoded_image: None,
            result: None
        }
    ));
    assert_eq!(source.state.condition_code, TWCC_OPERATIONERROR);
}

#[test]
fn end_transfer_failure_preserves_the_callers_pending_count() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    let mut pending = PendingTransfers { count: 7 };

    assert_eq!(source.end_transfer(&mut pending), TWRC_FAILURE);
    assert_eq!(pending.count, 7);
    assert_eq!(source.state.condition_code, TWCC_SEQERROR);
}

#[test]
fn image_stubs_fail_without_overwriting_the_condition_code() {
    let mut source = Gphoto2DataSource::new();
    source.state.condition_code = TWCC_SEQERROR;

    for (dat, msg) in [
        (DAT_CIECOLOR, MSG_GET),
        (DAT_EXTIMAGEINFO, MSG_GET),
        (DAT_IMAGEFILEXFER, MSG_GET),
        (DAT_GRAYRESPONSE, MSG_RESET),
        (DAT_RGBRESPONSE, MSG_SET),
        (DAT_IMAGELAYOUT, MSG_GETDEFAULT),
        (DAT_JPEGCOMPRESSION, MSG_GETCURRENT),
        (DAT_PALETTE8, MSG_RESET),
    ] {
        assert_eq!(
            source.dispatch(DG_IMAGE, dat, msg, &mut Data::None),
            TWRC_FAILURE
        );
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);
    }
}
