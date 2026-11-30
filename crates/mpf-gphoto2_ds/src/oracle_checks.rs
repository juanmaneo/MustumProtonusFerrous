use super::*;

#[test]
fn wine_open_initializes_twain_state_and_identity() {
    let mut source = Gphoto2DataSource::new();
    let app = Identity {
        id: 7,
        manufacturer: "DSM".into(),
        product_family: "TWAIN".into(),
        product_name: "Test application".into(),
    };
    let ds = Identity {
        id: 9,
        manufacturer: "Wine".into(),
        product_family: "gphoto2".into(),
        product_name: "Camera".into(),
    };
    let mut data = Data::IdentityOpen {
        app: app.clone(),
        source: ds.clone(),
        backend_open_succeeded: true,
    };

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_IDENTITY, MSG_OPENDS, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_OPEN);
    assert_eq!(source.state.transfer_mechanism, TWSX_MEMORY);
    assert_eq!(source.state.pixel_type, TWPT_RGB);
    assert_eq!(source.state.pixel_flavor, TWPF_CHOCOLATE);
    assert_eq!(source.source_identity, ds);
    assert_eq!(source.app_identity, app);
}

#[test]
fn wine_enable_without_ui_reports_transfer_ready() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    let mut data = Data::UserInterface(UserInterface {
        show_ui: false,
        camera_ui_accepted: false,
        file_count: 2,
    });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_USERINTERFACE, MSG_ENABLEDS, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);
    assert_eq!(source.state.file_count, 2);
    assert_eq!(source.download_flags, [false, false]);
    assert_eq!(source.notifications, [Notification::TransferReady]);
}

#[test]
fn wine_process_event_is_not_a_ds_event_and_clears_twain_message() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_ENABLED;
    let mut data = Data::Event(TwainEvent {
        message: MSG_CLOSEDSREQ,
    });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_EVENT, MSG_PROCESSEVENT, &mut data),
        TWRC_NOTDSEVENT
    );
    assert_eq!(data, Data::Event(TwainEvent { message: MSG_NULL }));
    assert_eq!(source.state.condition_code, TWCC_SUCCESS);
}

#[test]
fn wine_status_get_returns_and_clears_condition_code() {
    let mut source = Gphoto2DataSource::new();
    source.state.condition_code = TWCC_SEQERROR;
    let mut data = Data::Status(TwainStatus::default());

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_STATUS, MSG_GET, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(
        data,
        Data::Status(TwainStatus {
            condition_code: TWCC_SEQERROR
        })
    );
    assert_eq!(source.state.condition_code, TWCC_SUCCESS);
}

#[test]
fn wine_end_transfer_decrements_count_and_closes_when_empty() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    source.state.download_count = 1;
    source.state.progress_window_open = true;
    let mut data = Data::PendingTransfers(PendingTransfers { count: 99 });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_PENDINGXFERS, MSG_ENDXFER, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(data, Data::PendingTransfers(PendingTransfers { count: 0 }));
    assert_eq!(source.state.current_state, STATE_ENABLED);
    assert!(!source.state.progress_window_open);
    assert_eq!(source.notifications, [Notification::CloseSourceRequested]);
}

#[test]
fn wine_xfer_mechanism_get_and_reset_use_native_value() {
    let current = capability(
        capability::ICAP_XFERMECH,
        CapabilityAction::Get,
        Container::None,
        TWSX_MEMORY,
        TWPT_RGB,
        TWPF_CHOCOLATE,
    );
    assert_eq!(
        current.output,
        Some(CapabilityOutput::OneValue {
            item_type: capability::TWTY_UINT32,
            item: TWSX_MEMORY
        })
    );

    let reset = capability(
        capability::ICAP_XFERMECH,
        CapabilityAction::Reset,
        Container::None,
        TWSX_MEMORY,
        TWPT_RGB,
        TWPF_CHOCOLATE,
    );
    assert_eq!(reset.transfer_mechanism, TWSX_NATIVE);
}

#[test]
fn wine_pixel_flavor_get_returns_chocolate_then_vanilla_enumeration() {
    let result = capability(
        capability::ICAP_PIXELFLAVOR,
        CapabilityAction::Get,
        Container::None,
        TWSX_MEMORY,
        TWPT_RGB,
        TWPF_CHOCOLATE,
    );
    assert_eq!(
        result.output,
        Some(CapabilityOutput::Enumeration16 {
            values: vec![TWPF_CHOCOLATE, TWPF_VANILLA],
            current_index: 1,
            default_index: 1,
        })
    );
}

#[test]
fn wine_native_image_dispatch_returns_bottom_up_dib_and_changes_state() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFER_READY;
    source.state.file_count = 1;
    source.download_flags = vec![true];
    let image = DecodedImage::new(1, 2, 3, vec![1, 2, 3, 4, 5, 6]).unwrap();
    let mut data = Data::ImageNativeTransfer {
        decoded_image: Some(image),
        result: None,
    };

    assert_eq!(
        source.dispatch(DG_IMAGE, DAT_IMAGENATIVEXFER, MSG_GET, &mut data),
        TWRC_XFERDONE
    );
    assert!(matches!(
        data,
        Data::ImageNativeTransfer {
            result: Some(dib),
            ..
        } if dib.pixels == [6, 5, 4, 0, 3, 2, 1, 0]
    ));
    assert_eq!(source.state.current_state, STATE_TRANSFERRING);
}

#[test]
fn wine_camera_dialog_acceptance_reports_ready_but_does_not_select_files() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_OPEN;
    let mut data = Data::UserInterface(UserInterface {
        show_ui: true,
        camera_ui_accepted: true,
        file_count: 3,
    });

    assert_eq!(
        source.dispatch(DG_CONTROL, DAT_USERINTERFACE, MSG_ENABLEDS, &mut data),
        TWRC_SUCCESS
    );
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);
    assert_eq!(source.state.file_count, 3);
    assert_eq!(source.state.download_count, 0);
    assert_eq!(source.download_flags, [false, false, false]);
    assert_eq!(source.notifications, [Notification::TransferReady]);
}

#[test]
fn wine_end_transfer_wrapper_updates_the_callers_pending_count() {
    let mut source = Gphoto2DataSource::new();
    source.state.current_state = STATE_TRANSFERRING;
    source.state.download_count = 2;
    let mut pending = PendingTransfers { count: 99 };

    assert_eq!(source.end_transfer(&mut pending), TWRC_SUCCESS);
    assert_eq!(pending.count, 1);
    assert_eq!(source.state.current_state, STATE_TRANSFER_READY);
    assert!(source.notifications.is_empty());
    assert_eq!(source.state.condition_code, TWCC_SUCCESS);
}
