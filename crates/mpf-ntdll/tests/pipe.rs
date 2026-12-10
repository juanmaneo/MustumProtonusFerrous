//! Integration tests for `mpf_ntdll::pipe`.
//!
//! Tests named `test_nt_pipe_*` port deterministic portions of cases from Wine's
//! `dlls/ntdll/tests/pipe.c`. Tests named `ours_*` exercise model behaviour
//! that Wine does not isolate as a pure operation.
//!
//! # Skipped Wine cases
//!
//! - `test_create` handle access checks and real client opens (lines 303-363).
//!   The mode-compatibility matrix is represented by pure sharing checks.
//! - `test_overlapped`, `test_alertable`, `test_nonalertable`, `test_cancelio`,
//!   and `test_cancelsynchronousio` (lines 365-825): real asynchronous I/O,
//!   APCs, events, threads, and cancellation.
//! - `test_filepipeinfo`'s exact structure-length validation and handle-rights
//!   checks (lines 844-1032). The safe model covers mode values and
//!   disconnected-state rules only.
//! - `test_peek` and the peek subcases in `read_pipe_test` (lines 1042-1100,
//!   1183-1232): FSCTL output layouts and pending I/O.
//! - `test_transceive` (lines 1435-1464), `test_completion` (lines 1496-1768),
//!   and `test_blocking` (lines 1770-1897): FSCTL, completion-port and wait
//!   behavior.
//! - `test_volume_info`, `test_file_info`, and `test_security_info`: filesystem,
//!   security, and real-handle behavior.
//! - `test_pipe_local_info` (lines 2332-2435) is partially ported: configured
//!   type, configuration, maximum instances, explicit quotas, empty-queue
//!   availability, state/end, and read/completion modes are checked.
//!   `CurrentInstances` and incompatible-instance creation require named-object
//!   and handle-lifetime tracking.
//! - `ReadDataAvailable` is derived from unread payload bytes in the endpoint's
//!   queue. Non-empty `WriteQuotaAvailable` subtracts unread peer-inbox payload
//!   bytes from the explicit quota; native buffer-allocation and quota
//!   accounting remain unmodeled, so that formula is not claimed as a Wine
//!   assertion.
//! - Async-close cancellation (lines 3031-3142): live handle and cancellation
//!   behavior.
//! - `test_empty_name` (lines 2759-2948): object-directory and wait operations.
//! - `test_pipe_names`' Win32 path translation and real open checks (lines
//!   2950-3029). Only the literal NT object-name prefix and remainder are
//!   modelled here.
//!
//! # Deviations from Wine
//!
//! - Empty `\\Device\\NamedPipe` names are expected to return
//!   `STATUS_OBJECT_NAME_INVALID` by the Windows test, but Wine marks these
//!   cases `todo_wine` in `test_pipe_names` (lines 3005-3029).
//! - Positive absolute timeout values are not reproduced; Wine has FIXME notes
//!   about their handling in `unix/file.c`.
//! - Client-open sharing failures use `STATUS_SHARING_VIOLATION` as a pure
//!   compatibility assumption, not a status confirmed by the pipe-open path.

use std::time::Duration;

use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_DENIED, STATUS_BUFFER_OVERFLOW, STATUS_ILLEGAL_FUNCTION,
    STATUS_INVALID_PARAMETER, STATUS_OBJECT_NAME_INVALID, STATUS_SUCCESS,
};
use mpf_ntdll::pipe::{
    check_client_open, check_existing, relative_timeout, validate_pipe_name, ClientAccess,
    CompletionMode, CreateOptions, PipeConfiguration, PipeError, PipeInformation, PipeInstance,
    PipeLimits, PipeLocalInformation, PipeState, PipeType, ReadMode, Request, Sharing, Side,
};

fn options(
    sharing: u32,
    disposition: u32,
    pipe_type: u32,
    read_mode: u32,
    completion: u32,
) -> CreateOptions {
    CreateOptions::new(
        0x0012_0000,
        sharing,
        disposition,
        pipe_type,
        read_mode,
        completion,
        4,
    )
    .expect("valid pipe creation options")
}

fn connected_pipe(pipe_type: u32, read_mode: u32, completion: u32) -> PipeInstance {
    let mut pipe = PipeInstance::new(&options(3, 3, pipe_type, read_mode, completion));
    let listen_result = pipe.listen(Side::Server);
    if completion == 0 {
        assert_eq!(listen_result, Ok(Request::Pending));
    } else {
        assert_eq!(listen_result, Err(PipeError::PipeListening));
    }
    pipe.connect().expect("listening pipe connects");
    pipe
}

fn wine_local_info_options() -> CreateOptions {
    CreateOptions::new(0x4010_0080, 1, 2, 1, 0, 0, 1)
        .expect("Wine local-information pipe options are valid")
        .with_quotas(100, 200)
}

fn assert_wine_local_information(pipe: &PipeInstance, side: Side, expected_state: PipeState) {
    let expected_write_quota_available = match side {
        Side::Server => Some(200),
        Side::Client => Some(100),
    };
    let expected_local_information = PipeLocalInformation {
        pipe_type: PipeType::Message,
        configuration: PipeConfiguration::Outbound,
        maximum_instances: 1,
        inbound_quota: Some(100),
        outbound_quota: Some(200),
        read_data_available: 0,
        write_quota_available: expected_write_quota_available,
        state: expected_state,
        end: side,
    };
    assert_eq!(
        pipe.query_local_information(side),
        Ok(expected_local_information),
        "Wine reports these local fields for {side:?} in {expected_state:?} state"
    );

    let expected_pipe_information = PipeInformation {
        read_mode: ReadMode::Byte,
        completion_mode: CompletionMode::Blocking,
    };
    assert_eq!(
        pipe.query_pipe_information(side),
        Ok(expected_pipe_information),
        "Wine reports byte reads and blocking completion for {side:?}"
    );
}

#[test]
fn test_nt_pipe_name_prefix_and_literal_remainder() {
    assert_eq!(
        validate_pipe_name("\\Device\\NamedPipe\\wine\\..\\test"),
        Ok("wine\\..\\test")
    );
    assert_eq!(
        validate_pipe_name("\\device\\namedpipe\\wine/test"),
        Ok("wine/test")
    );
    assert_eq!(validate_pipe_name("\\Device\\NamedPipe\\\\"), Ok("\\"));
}

#[test]
fn test_nt_pipe_name_empty_or_missing_prefix_is_invalid() {
    assert_eq!(
        validate_pipe_name("\\Device\\NamedPipe\\"),
        Err(PipeError::InvalidName)
    );
    assert_eq!(
        validate_pipe_name("\\Device\\NamedPipe"),
        Err(PipeError::InvalidName)
    );
    assert_eq!(
        validate_pipe_name("\\\\.\\pipe\\name"),
        Err(PipeError::InvalidName)
    );
    assert_eq!(validate_pipe_name("é"), Err(PipeError::InvalidName));
    assert_eq!(PipeError::InvalidName.status(), STATUS_OBJECT_NAME_INVALID);
}

#[test]
fn test_nt_pipe_create_options_and_sharing_configuration() {
    assert_eq!(
        options(1, 1, 0, 0, 0).sharing().configuration(),
        PipeConfiguration::Outbound
    );
    assert_eq!(
        options(2, 1, 0, 0, 0).sharing().configuration(),
        PipeConfiguration::Inbound
    );
    assert_eq!(
        options(3, 1, 1, 1, 0).sharing().configuration(),
        PipeConfiguration::FullDuplex
    );
    assert_eq!(options(3, 1, 1, 1, 0).pipe_type(), PipeType::Message);
    assert_eq!(Sharing::try_from(1), Ok(Sharing::Read));
    assert_eq!(Sharing::try_from(2), Ok(Sharing::Write));
    assert_eq!(Sharing::try_from(3), Ok(Sharing::ReadWrite));
}

#[test]
fn test_nt_pipe_create_nonzero_flags_normalize_to_modes() {
    let creation_options = CreateOptions::new(0x0012_0000, 3, 3, 2, 2, 3, 4)
        .expect("nonzero pipe selectors select their true modes");
    let pipe = PipeInstance::new(&creation_options);

    assert_eq!(
        pipe.query_local_information(Side::Server)
            .expect("server local information")
            .pipe_type,
        PipeType::Message
    );
    assert_eq!(
        pipe.query_pipe_information(Side::Server),
        Ok(PipeInformation {
            read_mode: ReadMode::Message,
            completion_mode: CompletionMode::NonBlocking,
        })
    );
}

#[test]
fn test_nt_pipe_create_invalid_arguments_status_and_check_order() {
    assert_eq!(
        CreateOptions::new(1, 0, 1, 0, 0, 0, 1),
        Err(PipeError::InvalidParameter)
    );
    assert_eq!(
        CreateOptions::new(1, 4, 1, 0, 0, 0, 1),
        Err(PipeError::InvalidParameter)
    );
    assert_eq!(
        CreateOptions::new(1, 1, 1, 0, 1, 0, 1),
        Err(PipeError::InvalidParameter)
    );
    assert_eq!(
        CreateOptions::new(0, 1, 1, 0, 0, 0, 1),
        Err(PipeError::AccessDenied)
    );
    assert_eq!(
        CreateOptions::new(0, 1, 0, 0, 0, 0, 1),
        Err(PipeError::AccessDenied)
    );
    assert_eq!(
        CreateOptions::new(1, 1, 0, 0, 0, 0, 1),
        Err(PipeError::InvalidDisposition)
    );
    assert_eq!(
        CreateOptions::new(1, 1, 4, 0, 0, 0, 1),
        Err(PipeError::InvalidDisposition)
    );
    assert_eq!(
        CreateOptions::new(1, 1, 5, 0, 0, 0, 1),
        Err(PipeError::InvalidDisposition)
    );
    assert_eq!(PipeError::AccessDenied.status(), STATUS_ACCESS_DENIED);
    assert_eq!(
        PipeError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER
    );
}

#[test]
fn test_nt_pipe_existing_instance_limit_and_create_collision() {
    let requested = options(1, 1, 0, 0, 0);
    let full = PipeLimits {
        sharing: Sharing::Read,
        max_instances: 2,
        instances: 2,
    };
    assert_eq!(
        check_existing(&full, &requested),
        Err(PipeError::InstanceNotAvailable)
    );
    let mismatch = PipeLimits {
        sharing: Sharing::Write,
        max_instances: 3,
        instances: 1,
    };
    assert_eq!(
        check_existing(&mismatch, &requested),
        Err(PipeError::ExistingPipeDenied)
    );
    let create = options(1, 2, 0, 0, 0);
    let available = PipeLimits {
        sharing: Sharing::Read,
        max_instances: 3,
        instances: 1,
    };
    assert_eq!(
        check_existing(&available, &create),
        Err(PipeError::ExistingPipeDenied)
    );
    assert_eq!(check_existing(&available, &requested), Ok(()));
    assert_eq!(
        PipeError::InstanceNotAvailable.status(),
        i32::from_ne_bytes(0xC000_00AB_u32.to_ne_bytes())
    );
}

#[test]
fn test_nt_pipe_client_open_sharing_matrix() {
    assert_eq!(check_client_open(Sharing::Read, ClientAccess::Read), Ok(()));
    assert_eq!(check_client_open(Sharing::Read, ClientAccess::None), Ok(()));
    assert_eq!(
        check_client_open(Sharing::Read, ClientAccess::Write),
        Err(PipeError::SharingViolation)
    );
    assert_eq!(
        check_client_open(Sharing::Write, ClientAccess::Read),
        Err(PipeError::SharingViolation)
    );
    assert_eq!(
        check_client_open(Sharing::Write, ClientAccess::Write),
        Ok(())
    );
    assert_eq!(
        check_client_open(Sharing::ReadWrite, ClientAccess::ReadWrite),
        Ok(())
    );
    assert_eq!(
        PipeError::SharingViolation.status(),
        i32::from_ne_bytes(0xC000_0043_u32.to_ne_bytes())
    );
}

#[test]
fn test_nt_pipe_listen_state_statuses() {
    let mut pipe = PipeInstance::new(&options(3, 3, 0, 0, 0));
    assert_eq!(pipe.listen(Side::Client), Err(PipeError::IllegalFunction));
    assert_eq!(pipe.listen(Side::Server), Ok(Request::Pending));
    assert_eq!(pipe.state(), PipeState::Listening);
    assert_eq!(pipe.listen(Side::Server), Ok(Request::Pending));
    assert_eq!(pipe.connect(), Ok(()));
    assert_eq!(pipe.listen(Side::Server), Err(PipeError::PipeConnected));
    assert_eq!(PipeError::IllegalFunction.status(), STATUS_ILLEGAL_FUNCTION);
    assert_eq!(pipe.listen(Side::Server), Err(PipeError::PipeConnected));
    let mut nonblocking = PipeInstance::new(&options(3, 3, 0, 0, 1));
    assert_eq!(
        nonblocking.listen(Side::Server),
        Err(PipeError::PipeListening)
    );
    assert_eq!(nonblocking.state(), PipeState::Listening);
    assert_eq!(nonblocking.connect(), Ok(()));
    assert_eq!(
        nonblocking.listen(Side::Server),
        Err(PipeError::PipeConnected)
    );
    assert_eq!(nonblocking.close_client(), Ok(()));
    assert_eq!(
        nonblocking.listen(Side::Server),
        Err(PipeError::PipeClosing)
    );
}

#[test]
fn test_nt_pipe_state_read_disconnect_flush() {
    let mut pipe = PipeInstance::new(&options(3, 3, 0, 0, 0));
    assert_eq!(pipe.connect(), Err(PipeError::InvalidPipeState));
    assert_eq!(pipe.read(Side::Server, 1), Err(PipeError::PipeDisconnected));
    assert_eq!(pipe.flush(Side::Client), Err(PipeError::PipeDisconnected));
    assert_eq!(pipe.close_client(), Err(PipeError::PipeDisconnected));
    assert_eq!(pipe.disconnect(), Err(PipeError::PipeDisconnected));
    assert_eq!(pipe.listen(Side::Server), Ok(Request::Pending));
    assert_eq!(pipe.read(Side::Server, 1), Err(PipeError::PipeListening));
    assert_eq!(pipe.disconnect(), Err(PipeError::PipeListening));
    pipe.connect().expect("connect listening instance");
    assert_eq!(pipe.flush(Side::Client), Ok(()));
    assert_eq!(pipe.disconnect(), Ok(()));
    assert_eq!(pipe.state(), PipeState::Disconnected);
    assert_eq!(pipe.flush(Side::Server), Ok(()));
    assert_eq!(
        PipeError::InvalidPipeState.status(),
        i32::from_ne_bytes(0xC000_00AD_u32.to_ne_bytes())
    );
    assert_eq!(
        PipeError::PipeDisconnected.status(),
        i32::from_ne_bytes(0xC000_00B0_u32.to_ne_bytes())
    );
    assert_eq!(
        PipeError::PipeListening.status(),
        i32::from_ne_bytes(0xC000_00B3_u32.to_ne_bytes())
    );
}

#[test]
fn test_nt_pipe_message_read_partial_message_overflow() {
    let mut pipe = connected_pipe(1, 1, 0);
    pipe.write(Side::Client, &[0x41, 0x42])
        .expect("write a two-byte message");
    let first = pipe.read(Side::Server, 1).expect("read a message prefix");
    let Request::Complete(first_read) = first else {
        panic!("queued data completes the read")
    };
    assert_eq!(first_read.data(), &[0x41]);
    assert!(first_read.overflowed());
    assert_eq!(first_read.status(), STATUS_BUFFER_OVERFLOW);
    let second = pipe
        .read(Side::Server, 1)
        .expect("read the remaining message byte");
    let Request::Complete(second_read) = second else {
        panic!("remaining data completes the read")
    };
    assert_eq!(second_read.data(), &[0x42]);
    assert!(!second_read.overflowed());
    assert_eq!(second_read.status(), STATUS_SUCCESS);
}

#[test]
fn test_nt_pipe_byte_read_combines_messages() {
    let mut pipe = connected_pipe(1, 0, 0);
    pipe.write(Side::Client, &[1, 2])
        .expect("write first message");
    pipe.write(Side::Client, &[3, 4])
        .expect("write second message");
    let result = pipe
        .read(Side::Server, 3)
        .expect("read across message boundary");
    let Request::Complete(outcome) = result else {
        panic!("queued bytes complete the read")
    };
    assert_eq!(outcome.data(), &[1, 2, 3]);
    assert_eq!(outcome.status(), STATUS_SUCCESS);
}

#[test]
fn test_nt_pipe_read_pending_nonblocking_empty_and_closing() {
    let mut blocking = connected_pipe(0, 0, 0);
    assert_eq!(blocking.read(Side::Server, 5), Ok(Request::Pending));
    let mut nonblocking = connected_pipe(0, 0, 1);
    assert_eq!(nonblocking.read(Side::Server, 5), Err(PipeError::PipeEmpty));
    assert_eq!(
        PipeError::PipeEmpty.status(),
        i32::from_ne_bytes(0xC000_00D9_u32.to_ne_bytes())
    );
    nonblocking
        .write(Side::Client, &[7])
        .expect("queue data before close");
    nonblocking.close_client().expect("close connected client");
    let queued = nonblocking
        .read(Side::Server, 1)
        .expect("read queued data while closing");
    assert!(matches!(queued, Request::Complete(_)));
    assert_eq!(
        nonblocking.read(Side::Server, 1),
        Err(PipeError::PipeBroken)
    );
    assert_eq!(
        PipeError::PipeBroken.status(),
        i32::from_ne_bytes(0xC000_014B_u32.to_ne_bytes())
    );
}

#[test]
fn test_nt_pipe_write_state_statuses() {
    let mut pipe = PipeInstance::new(&options(3, 3, 0, 0, 0));
    assert_eq!(
        pipe.write(Side::Server, &[1]),
        Err(PipeError::PipeDisconnected)
    );
    pipe.listen(Side::Server).expect("listen before write");
    assert_eq!(
        pipe.write(Side::Server, &[1]),
        Err(PipeError::PipeListening)
    );
    pipe.connect().expect("connect before closing");
    pipe.close_client().expect("close client before write");
    assert_eq!(pipe.write(Side::Server, &[1]), Err(PipeError::PipeClosing));
    assert_eq!(
        PipeError::PipeClosing.status(),
        i32::from_ne_bytes(0xC000_00B1_u32.to_ne_bytes())
    );
}

#[test]
fn test_nt_pipe_set_information_flags_and_byte_type() {
    let mut message = connected_pipe(1, 0, 0);
    assert_eq!(message.set_information(Side::Client, 1, 1), Ok(()));
    let mut byte = connected_pipe(0, 0, 0);
    assert_eq!(
        byte.set_information(Side::Server, 1, 0),
        Err(PipeError::InvalidParameter)
    );
    assert_eq!(
        byte.set_information(Side::Server, 2, 0),
        Err(PipeError::InvalidParameter)
    );
    assert_eq!(
        byte.set_information(Side::Server, 0, 2),
        Err(PipeError::InvalidParameter)
    );
    let mut disconnected = PipeInstance::new(&options(3, 3, 1, 0, 0));
    assert_eq!(
        disconnected.set_information(Side::Client, 0, 0),
        Err(PipeError::PipeDisconnected)
    );
    assert_eq!(disconnected.set_information(Side::Server, 0, 1), Ok(()));
    assert_eq!(
        PipeError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER
    );
}

#[test]
fn test_nt_pipe_local_information_matches_wine_configuration_and_states() {
    let creation_options = wine_local_info_options();
    let mut pipe = PipeInstance::new(&creation_options);

    assert_eq!(
        pipe.listen(Side::Server),
        Ok(Request::Pending),
        "the initial server listen enters Wine's listening state"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Listening);
    assert_eq!(
        pipe.listen(Side::Server),
        Ok(Request::Pending),
        "repeated blocking listens remain pending"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Listening);

    assert_eq!(
        pipe.connect(),
        Ok(()),
        "a listening server accepts the Wine test client"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Connected);
    assert_wine_local_information(&pipe, Side::Client, PipeState::Connected);

    assert_eq!(
        pipe.close_client(),
        Ok(()),
        "closing the client leaves the server end in Wine's closing state"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Closing);
    assert_eq!(
        pipe.disconnect(),
        Ok(()),
        "the server disconnects the closing instance"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Disconnected);

    let mut server_closed_pipe = PipeInstance::new(&creation_options);
    assert_eq!(
        server_closed_pipe.listen(Side::Server),
        Ok(Request::Pending),
        "the second server enters Wine's listening state"
    );
    assert_eq!(
        server_closed_pipe.connect(),
        Ok(()),
        "the second server accepts its client"
    );
    assert_eq!(
        server_closed_pipe.close_server(),
        Ok(()),
        "closing the server leaves the client in Wine's closing state"
    );
    assert_wine_local_information(&server_closed_pipe, Side::Client, PipeState::Closing);
}

#[test]
fn test_nt_pipe_local_information_tracks_queue_bytes_and_quota() {
    let creation_options = wine_local_info_options();
    let mut pipe = PipeInstance::new(&creation_options);
    assert_eq!(
        pipe.listen(Side::Server),
        Ok(Request::Pending),
        "the server listens before queue-local information is queried"
    );
    assert_eq!(
        pipe.connect(),
        Ok(()),
        "the server connects before either endpoint writes"
    );

    let first_client_payload = [0; 6];
    let second_client_payload = [0; 4];
    let server_payload = [0; 10];
    assert_eq!(
        pipe.write(Side::Client, &first_client_payload),
        Ok(()),
        "the first client payload is queued in the server inbox"
    );
    assert_eq!(
        pipe.write(Side::Client, &second_client_payload),
        Ok(()),
        "the second client payload is queued in the server inbox"
    );
    assert_eq!(
        pipe.write(Side::Server, &server_payload),
        Ok(()),
        "server payload is queued in the client inbox"
    );

    let server_info_after_writes = pipe
        .query_local_information(Side::Server)
        .expect("server local information is available while connected");
    assert_eq!(
        server_info_after_writes.read_data_available, 10,
        "server read availability counts client payload"
    );
    assert_eq!(
        server_info_after_writes.write_quota_available,
        Some(190),
        "server outbound quota accounts for queued client-readable payload"
    );

    let client_info_after_writes = pipe
        .query_local_information(Side::Client)
        .expect("client local information is available while connected");
    assert_eq!(
        client_info_after_writes.read_data_available, 10,
        "client read availability counts server payload"
    );
    assert_eq!(
        client_info_after_writes.write_quota_available,
        Some(90),
        "client inbound quota accounts for queued server-readable payload"
    );

    let server_read = pipe
        .read(Side::Server, 4)
        .expect("server reads a prefix of the client payload");
    let Request::Complete(server_read_outcome) = server_read else {
        panic!("queued client data completes the server read");
    };
    assert_eq!(
        server_read_outcome.data(),
        &[0; 4],
        "server read consumes the requested client payload prefix"
    );
    let server_info_after_partial_read = pipe
        .query_local_information(Side::Server)
        .expect("server local information remains available after a partial read");
    assert_eq!(
        server_info_after_partial_read.read_data_available, 6,
        "server read availability excludes the consumed prefix"
    );
    let client_info_after_partial_read = pipe
        .query_local_information(Side::Client)
        .expect("client local information remains available after a partial read");
    assert_eq!(
        client_info_after_partial_read.write_quota_available,
        Some(94),
        "client quota increases by the bytes consumed from the server inbox"
    );

    let client_read = pipe
        .read(Side::Client, 10)
        .expect("client reads all queued server payload");
    let Request::Complete(client_read_outcome) = client_read else {
        panic!("queued server data completes the client read");
    };
    assert_eq!(
        client_read_outcome.data(),
        &server_payload,
        "client read consumes the queued server payload"
    );
    let client_info_after_read = pipe
        .query_local_information(Side::Client)
        .expect("client local information reflects the emptied client inbox");
    assert_eq!(
        client_info_after_read.read_data_available, 0,
        "client read availability is zero after consuming all server payload"
    );
    assert_eq!(
        client_info_after_read.write_quota_available,
        Some(94),
        "client quota still accounts for unread client payload in the server inbox"
    );
    let server_info_after_client_read = pipe
        .query_local_information(Side::Server)
        .expect("server local information reflects the emptied client inbox");
    assert_eq!(
        server_info_after_client_read.write_quota_available,
        Some(200),
        "server outbound quota is restored after the client consumes its payload"
    );

    let remaining_server_read = pipe
        .read(Side::Server, 6)
        .expect("server reads the remaining client payload");
    let Request::Complete(remaining_server_read_outcome) = remaining_server_read else {
        panic!("remaining queued client data completes the server read");
    };
    assert_eq!(
        remaining_server_read_outcome.data(),
        &[0; 6],
        "server read consumes the remaining client payload"
    );
    let server_info_after_full_read = pipe
        .query_local_information(Side::Server)
        .expect("server local information reflects the emptied server inbox");
    assert_eq!(
        server_info_after_full_read.read_data_available, 0,
        "server read availability is zero after consuming all client payload"
    );
    let client_info_after_full_server_read = pipe
        .query_local_information(Side::Client)
        .expect("client local information reflects the emptied server inbox");
    assert_eq!(
        client_info_after_full_server_read.write_quota_available,
        Some(100),
        "client inbound quota is restored after the server consumes its payload"
    );
}

#[test]
fn ours_local_information_keeps_unconfigured_write_quota_unknown() {
    let pipe = connected_pipe(0, 0, 0);
    let local_information = pipe
        .query_local_information(Side::Server)
        .expect("server local information is available while connected");
    assert_eq!(
        local_information.read_data_available, 0,
        "an empty server inbox has no readable bytes"
    );
    assert_eq!(
        local_information.write_quota_available, None,
        "the model does not invent a write quota that was not configured"
    );
}

#[test]
fn test_nt_pipe_local_information_disconnected_client_errors() {
    let creation_options = wine_local_info_options();
    let mut pipe = PipeInstance::new(&creation_options);
    assert_eq!(
        pipe.close_server(),
        Err(PipeError::PipeDisconnected),
        "closing an unconnected server reports STATUS_PIPE_DISCONNECTED"
    );
    assert_eq!(
        pipe.listen(Side::Server),
        Ok(Request::Pending),
        "the server listens before connecting a client"
    );
    assert_eq!(
        pipe.connect(),
        Ok(()),
        "the disconnected-client query case starts with a connected client"
    );
    assert_eq!(
        pipe.disconnect(),
        Ok(()),
        "disconnecting the server returns the client end to Wine's disconnected state"
    );
    assert_wine_local_information(&pipe, Side::Server, PipeState::Disconnected);
    assert_eq!(
        pipe.query_local_information(Side::Client),
        Err(PipeError::PipeDisconnected),
        "Wine reports STATUS_PIPE_DISCONNECTED for local information on a disconnected client"
    );
    assert_eq!(
        pipe.query_pipe_information(Side::Client),
        Err(PipeError::PipeDisconnected),
        "Wine reports STATUS_PIPE_DISCONNECTED for pipe information on a disconnected client"
    );
    assert_eq!(
        pipe.set_information(Side::Server, 0, 0),
        Ok(()),
        "Wine accepts unchanged pipe modes on the disconnected server"
    );
    assert_eq!(
        pipe.set_information(Side::Client, 0, 0),
        Err(PipeError::PipeDisconnected),
        "Wine rejects pipe-mode updates on a disconnected client"
    );
}

#[test]
fn test_nt_pipe_relative_timeout_units() {
    assert_eq!(relative_timeout(0), Ok(Duration::ZERO));
    assert_eq!(relative_timeout(-1), Ok(Duration::from_nanos(100)));
    assert_eq!(relative_timeout(-100_000_000), Ok(Duration::from_secs(10)));
    assert_eq!(relative_timeout(1), Err(PipeError::AbsoluteTimeout));
    assert_eq!(relative_timeout(i64::MIN), Err(PipeError::TimeoutOverflow));
    assert_eq!(
        PipeError::AbsoluteTimeout.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        PipeError::TimeoutOverflow.status(),
        STATUS_INVALID_PARAMETER
    );
}

#[test]
fn ours_byte_empty_write_does_not_create_readable_data() {
    let mut pipe = connected_pipe(0, 0, 1);
    assert_eq!(pipe.write(Side::Client, &[]), Ok(()));
    assert_eq!(pipe.read(Side::Server, 1), Err(PipeError::PipeEmpty));
}

#[test]
fn ours_instance_creation_preserves_maximum() {
    assert_eq!(options(3, 3, 0, 0, 0).max_instances(), 4);
}

#[test]
fn ours_pipe_error_display_and_remaining_statuses() {
    assert_eq!(
        PipeError::InvalidDisposition.status(),
        STATUS_INVALID_PARAMETER,
        "invalid dispositions use STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        PipeError::ExistingPipeDenied.status(),
        STATUS_ACCESS_DENIED,
        "an existing pipe denied by its configuration uses STATUS_ACCESS_DENIED"
    );
    assert_eq!(
        PipeError::PipeConnected.status(),
        i32::from_ne_bytes(0xC000_00B2_u32.to_ne_bytes()),
        "a connected pipe uses STATUS_PIPE_CONNECTED"
    );
}

#[test]
fn ours_pipe_error_display_names_the_failed_operation() {
    assert_eq!(
        PipeError::InvalidName.to_string(),
        "named pipe operation failed: InvalidName",
        "pipe errors describe the failed operation"
    );
}

#[test]
fn ours_pipe_wrong_long_prefix_is_invalid() {
    assert_eq!(
        validate_pipe_name("\\Device\\WrongPipe\\name"),
        Err(PipeError::InvalidName),
        "a sufficiently long non-NT prefix is rejected"
    );
}

#[test]
fn ours_byte_read_stops_when_queue_runs_out() {
    let mut pipe = connected_pipe(0, 0, 0);
    pipe.write(Side::Client, &[1])
        .expect("the client writes one byte to the server");
    let outcome = pipe
        .read(Side::Server, 2)
        .expect("the server reads queued data");
    let Request::Complete(result) = outcome else {
        panic!("queued bytes complete the read");
    };
    assert_eq!(result.data(), &[1], "the read returns all queued bytes");
}

#[test]
fn ours_server_write_is_read_by_client() {
    let mut pipe = connected_pipe(0, 0, 0);
    pipe.write(Side::Server, &[3, 4])
        .expect("the server writes bytes to the client");
    let outcome = pipe
        .read(Side::Client, 2)
        .expect("the client reads the bytes");
    let Request::Complete(result) = outcome else {
        panic!("queued bytes complete the client read");
    };
    assert_eq!(
        result.data(),
        &[3, 4],
        "the client receives the server bytes"
    );
}

#[test]
fn ours_set_information_selects_blocking_completion() {
    let mut pipe = connected_pipe(0, 0, 0);
    assert_eq!(
        pipe.set_information(Side::Server, 0, 0),
        Ok(()),
        "zero completion mode selects blocking reads"
    );
}
