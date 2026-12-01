//! Oracles are Wine `dlls/windows.storage/{main.c,streams.c,async.c}` and
//! `dlls/windows.storage/tests/storage.c`, not Windows behavior that Wine has not implemented.
use super::*;

#[test]
fn activation_and_reference_stubs() {
    // main.c: DllGetActivationFactory; storage.c:158-188 and 289-325.
    for (name, expected) in [
        (
            RUNTIME_CLASS_RANDOM_ACCESS_STREAM_REFERENCE,
            ActivationFactory::RandomAccessStreamReference,
        ),
        (
            RUNTIME_CLASS_IN_MEMORY_RANDOM_ACCESS_STREAM,
            ActivationFactory::InMemoryRandomAccessStream,
        ),
    ] {
        assert_eq!(dll_get_activation_factory(name), Ok(expected));
        assert_eq!(
            dll_get_activation_factory(&format!("{name}\0ignored")),
            Ok(expected)
        );
        assert_eq!(
            dll_get_activation_factory(&name.to_lowercase()),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory(&format!("{name}x")),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        for iid in [
            Interface::IUnknown,
            Interface::IInspectable,
            Interface::IAgileObject,
            Interface::IActivationFactory,
        ] {
            assert_eq!(
                expected.query_interface(iid),
                Ok(Interface::IActivationFactory)
            );
        }
        assert_eq!(
            expected.query_interface(Interface::IInputStream),
            Err(E_NOINTERFACE)
        );
        assert_eq!(expected.get_iids(), E_NOTIMPL);
        assert_eq!(expected.get_runtime_class_name(), E_NOTIMPL);
        assert_eq!(expected.get_trust_level(), E_NOTIMPL);
    }
    for name in [
        "",
        "\0",
        "Windows.Storage.Streams.Buffer",
        "not a class",
        "é",
    ] {
        assert_eq!(
            dll_get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    let factory = ActivationFactory::RandomAccessStreamReference;
    assert_eq!(factory.activate_instance(), (S_OK, None)); // streams.c: factory_ActivateInstance
    assert_eq!(
        factory.query_interface(Interface::IRandomAccessStreamReferenceStatics),
        Ok(Interface::IRandomAccessStreamReferenceStatics)
    );
    let factory = ActivationFactory::InMemoryRandomAccessStream;
    assert_eq!(
        factory.query_interface(Interface::IRandomAccessStreamReferenceStatics),
        Err(E_NOINTERFACE)
    );
    let (hr, instance) = factory.activate_instance();
    assert_eq!(hr, S_OK);
    let stream = instance.unwrap();
    assert_eq!(stream, MemoryStream::default());
    let statics = RandomAccessStreamReferenceStatics;
    assert_eq!(
        statics.query_interface(Interface::IUnknown),
        Ok(Interface::IActivationFactory)
    );
    assert_eq!(statics.create_from_file(), E_NOTIMPL);
    assert_eq!(statics.create_from_uri(), E_NOTIMPL);
    assert_eq!(statics.create_from_stream(None), E_POINTER); // storage.c:186-188
    assert_eq!(statics.create_from_stream(Some(&stream)), E_NOTIMPL);
}

fn write(stream: &mut MemoryStream, buffer: &Buffer, count: u32) {
    // storage.c: output_stream_write_, 236-253.
    assert_eq!(buffer.set_length(count), S_OK);
    let op = stream.write(Some(buffer)).unwrap();
    assert_eq!(op.info().get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(op.info().get_error_code(), (S_OK, S_OK));
    assert_eq!(op.get_results(), (S_OK, count));
}

fn read(stream: &mut MemoryStream, buffer: &Buffer, count: u32, length: u32) {
    // storage.c: input_stream_read_, 257-271; identity checks at 409,421,438,476.
    let op = stream
        .read(Some(buffer), count, INPUT_STREAM_OPTIONS_NONE)
        .unwrap();
    assert_eq!(op.info().get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(op.info().get_error_code(), (S_OK, S_OK));
    let (hr, result) = op.get_results();
    assert_eq!(hr, S_OK);
    assert!(result.unwrap().ptr_eq(buffer));
    assert_eq!(buffer.length(), length);
}

#[test]
fn wine_in_memory_stream_sequence() {
    // storage.c: test_InMemoryRandomAccessStream, 349-519, same sizes and payloads.
    let mut stream = MemoryStream::new();
    let buffer = Buffer::new(17);
    assert_eq!(stream.size(), (S_OK, 0));
    assert_eq!(stream.position(), (S_OK, 0));
    assert_eq!(stream.seek(16), S_OK);
    assert_eq!(stream.size(), (S_OK, 0));
    assert_eq!(stream.position(), (S_OK, 16));
    write(&mut stream, &buffer, 0);
    assert_eq!(stream.size(), (S_OK, 0));
    buffer.write_data(&[0xab]);
    write(&mut stream, &buffer, 1);
    assert_eq!(stream.size(), (S_OK, 17));
    assert_eq!(stream.seek(0), S_OK);
    buffer.write_data(&0xdead_beef_cafe_f00du64.to_le_bytes());
    write(&mut stream, &buffer, 8);
    assert_eq!(stream.size(), (S_OK, 17));
    assert_eq!(stream.position(), (S_OK, 8));
    assert_eq!(stream.write(None).unwrap_err(), E_POINTER);
    buffer.write_data(&[0xcd; 17]);
    assert_eq!(stream.seek(0), S_OK);
    read(&mut stream, &buffer, 0, 0);
    let op = stream.read(Some(&buffer), 20, 0).unwrap();
    assert_eq!(op.info().get_status(), (S_OK, AsyncStatus::Error));
    assert_eq!(op.info().get_error_code(), (S_OK, E_INVALIDARG));
    let (hr, result) = op.get_results();
    assert_eq!(hr, E_INVALIDARG);
    assert!(result.is_none());
    assert_eq!(buffer.length(), 0);
    assert_eq!(buffer.data(), [0xcd; 17]);
    read(&mut stream, &buffer, 17, 17);
    let data = buffer.data();
    assert_eq!(&data[..8], &0xdead_beef_cafe_f00du64.to_le_bytes());
    assert_eq!(data[16], 0xab);
    assert_eq!(&data[8..16], &[0; 8]); // streams.c: require_capacity zero-fill
    assert_eq!(stream.position(), (S_OK, 17));
    assert_eq!(stream.seek(18), S_OK);
    read(&mut stream, &buffer, 1, 0);
    assert_eq!(stream.read(None, 1, 0).unwrap_err(), E_POINTER);
    assert_eq!(stream.can_read(), (S_OK, true));
    assert_eq!(stream.can_write(), (S_OK, true));
    assert_eq!(stream.set_size(0x100000), S_OK);
    assert_eq!(stream.size(), (S_OK, 0x100000));
    assert_eq!(stream.position(), (S_OK, 18));
    assert_eq!(stream.seek(0xffff8), S_OK);
    read(&mut stream, &buffer, 8, 8);
    assert_eq!(&buffer.data()[..8], &[0; 8]);
    assert_eq!(stream.close(), S_OK);
    assert_eq!(stream.write(Some(&buffer)).unwrap_err(), RO_E_CLOSED);
    assert_eq!(stream.read(Some(&buffer), 0, 0).unwrap_err(), RO_E_CLOSED);
    assert_eq!(stream.seek(0), RO_E_CLOSED);
    assert_eq!(stream.size(), (RO_E_CLOSED, 0));
    assert_eq!(stream.set_size(1), RO_E_CLOSED);
    assert_eq!(stream.position(), (RO_E_CLOSED, 0x100000));
    assert_eq!(stream.can_read(), (S_OK, true));
    assert_eq!(stream.can_write(), (S_OK, true));
}

#[test]
fn buffer_identity_capacity_and_length() {
    // wintypes/buffer.c: buffer_factory_statics_Create and buffer_{get_Capacity,get_Length,put_Length}.
    // The storage test constructs this external IBuffer at storage.c:349 and writes its raw data.
    let buffer = Buffer::new(3);
    assert_eq!(buffer.capacity(), 3);
    assert_eq!(buffer.length(), 0);
    assert_eq!(buffer.set_length(3), S_OK);
    assert_eq!(buffer.set_length(4), E_INVALIDARG);
    assert_eq!(buffer.length(), 3);
    buffer.write_data(&[1, 2, 3, 4]);
    assert_eq!(buffer.data(), [1, 2, 3]);
    let alias = buffer.clone();
    assert!(buffer.ptr_eq(&alias));
    assert!(!buffer.ptr_eq(&Buffer::new(3)));
    alias.write_data(&[4]);
    assert_eq!(buffer.data(), [4, 2, 3]);
    assert_eq!(alias.set_length(1), S_OK);
    assert_eq!(buffer.length(), 1);
    let empty = Buffer::new(0);
    empty.write_data(&[1]);
    assert!(empty.data().is_empty());
    assert_eq!(empty.set_length(1), E_INVALIDARG);
}

#[test]
fn stream_shrink_regrow_partial_and_ignored_options() {
    // streams.c: put_Size changes only size, require_capacity zeros ONLY newly allocated bytes;
    // memory_stream_read clips count, ReadAsync ignores options.
    let mut stream = MemoryStream::new();
    let buffer = Buffer::new(4);
    buffer.write_data(&[1, 2, 3, 4]);
    write(&mut stream, &buffer, 4);
    assert_eq!(stream.set_size(1), S_OK);
    assert_eq!(stream.position(), (S_OK, 4));
    assert_eq!(stream.set_size(4), S_OK);
    assert_eq!(stream.seek(0), S_OK);
    for options in [0, 1, 2, 3, u32::MAX] {
        assert_eq!(stream.seek(2), S_OK);
        buffer.write_data(&[0xcc; 4]);
        let op = stream.read(Some(&buffer), 4, options).unwrap();
        assert_eq!(op.get_results().0, S_OK);
        assert_eq!(buffer.length(), 2);
        assert_eq!(buffer.data(), [3, 4, 0xcc, 0xcc]);
        assert_eq!(stream.position(), (S_OK, 4));
    }
    read(&mut stream, &buffer, 4, 0); // exactly EOF
    assert_eq!(stream.set_size(0), S_OK);
    assert_eq!(stream.seek(1), S_OK);
    buffer.write_data(&[9]);
    write(&mut stream, &buffer, 1);
    assert_eq!(stream.set_size(4), S_OK);
    assert_eq!(stream.seek(0), S_OK);
    read(&mut stream, &buffer, 4, 4);
    assert_eq!(buffer.data(), [1, 9, 3, 4]);
    // Cover 1.5x growth (rather than a request larger than the growth factor).
    assert_eq!(stream.set_size(0x1001), S_OK);
    assert_eq!(stream.seek(0x1000), S_OK);
    read(&mut stream, &buffer, 4, 1);
    assert_eq!(buffer.data()[0], 0);
}

#[test]
fn stream_stubs_interfaces_and_closed_validation_order() {
    // streams.c: QueryInterface, metadata stubs, Get*StreamAt, CloneStream, FlushAsync;
    // ReadAsync/WriteAsync test !buffer BEFORE closed. Close unconditionally sets TRUE.
    let mut stream = MemoryStream::new();
    for iid in [
        Interface::IUnknown,
        Interface::IInspectable,
        Interface::IRandomAccessStream,
    ] {
        assert_eq!(
            stream.query_interface(iid),
            Ok(Interface::IRandomAccessStream)
        );
    }
    for iid in [
        Interface::IInputStream,
        Interface::IOutputStream,
        Interface::IClosable,
    ] {
        assert_eq!(stream.query_interface(iid), Ok(iid));
    }
    assert_eq!(
        stream.query_interface(Interface::IAgileObject),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        stream.query_interface(Interface::IBufferByteAccess),
        Err(E_NOINTERFACE)
    );
    assert_eq!(stream.flush(), E_NOTIMPL);
    for closed in [false, true] {
        if closed {
            assert_eq!(stream.close(), S_OK);
            assert_eq!(stream.close(), S_OK);
            assert_eq!(stream.flush(), RO_E_CLOSED);
        }
        assert_eq!(stream.get_iids(), E_NOTIMPL);
        assert_eq!(stream.get_runtime_class_name(), E_NOTIMPL);
        assert_eq!(stream.get_trust_level(), E_NOTIMPL);
        assert_eq!(stream.clone_stream(), E_NOTIMPL);
        assert_eq!(stream.get_input_stream_at(u64::MAX), E_NOTIMPL);
        assert_eq!(stream.get_output_stream_at(u64::MAX), E_NOTIMPL);
        assert_eq!(
            stream.read(None, u32::MAX, u32::MAX).unwrap_err(),
            E_POINTER
        );
        assert_eq!(stream.write(None).unwrap_err(), E_POINTER);
    }
}

#[test]
fn stream_overflow_and_reservation_failure_are_operation_errors() {
    // streams.c: memory_stream_output_async detects pos+length wrap and require_capacity failure.
    // Use impossible Vec capacities, never an allocation intended to exhaust actual RAM.
    let mut stream = MemoryStream::new();
    let buffer = Buffer::new(1);
    buffer.write_data(&[0xab]);
    assert_eq!(stream.seek(usize::MAX as u64), S_OK);
    write(&mut stream, &buffer, 0); // empty write does not check the addition
    assert_eq!(stream.size(), (S_OK, 0));
    assert_eq!(buffer.set_length(1), S_OK);
    let op = stream.write(Some(&buffer)).unwrap();
    assert_eq!(op.get_results(), (HRESULT_ERROR_DISK_FULL, 0));
    assert_eq!(op.info().get_status(), (S_OK, AsyncStatus::Error));
    assert_eq!(stream.seek(isize::MAX as u64), S_OK);
    assert_eq!(
        stream.write(Some(&buffer)).unwrap().get_results(),
        (HRESULT_ERROR_DISK_FULL, 0)
    );
    assert_eq!(stream.set_size(usize::MAX as u64), HRESULT_ERROR_DISK_FULL);
    assert_eq!(stream.size(), (S_OK, 0));
    read(&mut stream, &buffer, 1, 0);
    assert_eq!(stream.position(), (S_OK, isize::MAX as u64));
    #[cfg(target_pointer_width = "32")]
    {
        assert_eq!(stream.seek(u64::MAX), HRESULT_ERROR_DISK_FULL);
        assert_eq!(stream.set_size(u64::MAX), HRESULT_ERROR_DISK_FULL);
    }
}

#[test]
fn async_started_canceled_and_closed() {
    // async.c: async_info_create, get_Id/Status/ErrorCode, Cancel, Close, get_Result (160-318).
    // storage.c: check_async_info_ (203-232) also requires id != 0 and closed output values.
    let mut info = AsyncInfo::<u32>::default();
    assert_eq!(info.get_id(), (S_OK, 1));
    assert_eq!(info.get_status(), (S_OK, AsyncStatus::Started));
    assert_eq!(info.get_error_code(), (S_OK, S_OK));
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_completed(), (S_OK, false));
    assert_eq!(info.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.get_status(), (S_OK, AsyncStatus::Canceled));
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_error_code(), (S_OK, S_OK));
    assert_eq!(info.close(), S_OK);
    assert_eq!(info.close(), S_OK);
    assert_eq!(info.cancel(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(info.get_id(), (E_ILLEGAL_METHOD_CALL, 1));
    assert_eq!(
        info.get_status(),
        (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed)
    );
    assert_eq!(
        info.get_error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_completed(), (E_ILLEGAL_METHOD_CALL, false));
    assert_eq!(info.put_completed(Handler::Set), Err(E_ILLEGAL_METHOD_CALL));
}

#[test]
fn async_pending_completion_and_handler_assignment() {
    // async.c: async_info_complete (178-209) only defers STATUS_PENDING in synchronous calls;
    // put_Completed/get_Completed (112-158) distinguish unset from an assigned NULL handler.
    let mut info = AsyncInfo::new();
    assert_eq!(info.put_completed(Handler::Set), Ok(None));
    assert_eq!(info.get_completed(), (S_OK, true));
    assert_eq!(
        info.put_completed(Handler::Null),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(
        info.complete(false, STATUS_PENDING, Some(99)),
        Completion::Pending
    );
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_error_code(), (S_OK, S_OK));
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(
        info.complete(true, S_OK, Some(17)),
        Completion::Done {
            invoked: Some(AsyncStatus::Completed)
        }
    );
    assert_eq!(info.get_result(), (S_OK, Some(17)));
    assert_eq!(info.get_completed(), (S_OK, false));
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(
        info.put_completed(Handler::Set),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(info.close(), S_OK);
    let mut info = AsyncInfo::<u32>::new();
    assert_eq!(info.put_completed(Handler::Null), Ok(None));
    assert_eq!(
        info.put_completed(Handler::Set),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(
        info.complete(true, STATUS_PENDING, None),
        Completion::Done { invoked: None }
    );
    assert_eq!(info.get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(info.get_result(), (STATUS_PENDING, None));
}

#[test]
fn async_late_handlers_errors_and_completion_after_close() {
    // async.c: put_Completed invokes at status > Started, including Canceled and Error;
    // complete preserves Closed, but still stores the result and invokes a retained handler.
    for (hr, status) in [
        (S_OK, AsyncStatus::Completed),
        (E_INVALIDARG, AsyncStatus::Error),
        (1, AsyncStatus::Completed),
    ] {
        let mut info = AsyncInfo::new();
        assert_eq!(
            info.complete(false, hr, Some(23)),
            Completion::Done { invoked: None }
        );
        assert_eq!(info.get_result(), (hr, Some(23)));
        assert_eq!(info.get_error_code(), (S_OK, hr));
        assert_eq!(info.cancel(), S_OK);
        assert_eq!(info.get_status(), (S_OK, status));
        assert_eq!(info.put_completed(Handler::Set), Ok(Some(status)));
        assert_eq!(info.get_completed(), (S_OK, false));
        assert_eq!(
            info.put_completed(Handler::Null),
            Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
        );
    }
    let mut info = AsyncInfo::<u32>::new();
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(
        info.put_completed(Handler::Set),
        Ok(Some(AsyncStatus::Canceled))
    );
    let mut info = AsyncInfo::<u32>::new();
    assert_eq!(info.put_completed(Handler::Set), Ok(None));
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.close(), S_OK);
    assert_eq!(info.get_completed(), (E_ILLEGAL_METHOD_CALL, true));
    assert_eq!(
        info.complete(true, E_INVALIDARG, None),
        Completion::Done {
            invoked: Some(AsyncStatus::Closed)
        }
    );
    assert_eq!(
        info.get_status(),
        (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed)
    );
    assert_eq!(info.get_completed(), (E_ILLEGAL_METHOD_CALL, false));
}

#[test]
fn operation_wrappers_metadata_and_results() {
    // async.c: DEFINE_IASYNCOPERATIONWITHPROGRESS, especially GetRuntimeClassName ARRAY_SIZE
    // (428-432), stub Progress and GetResults zero-initialized PROPVARIANT (463-476).
    let (mut op, completion) = WriteOperation::start(CallbackOutput {
        hr: STATUS_PENDING,
        value: None,
    });
    assert_eq!(completion, Completion::Pending);
    assert_eq!(op.get_results(), (E_ILLEGAL_METHOD_CALL, 0));
    assert_eq!(
        op.runtime_class_name(),
        "Windows.Foundation.IAsyncOperationWithProgress`2<UInt32,UInt32>\0"
    );
    for iid in [
        Interface::IUnknown,
        Interface::IInspectable,
        Interface::IAgileObject,
        Interface::IAsyncOperationWithProgressUInt32UInt32,
    ] {
        assert_eq!(
            op.query_interface(iid),
            Ok(Interface::IAsyncOperationWithProgressUInt32UInt32)
        );
    }
    for iid in [Interface::IAsyncInfo, Interface::IAsyncInfoImpl] {
        assert_eq!(op.query_interface(iid), Ok(iid));
    }
    assert_eq!(
        op.query_interface(Interface::IAsyncOperationWithProgressBufferUInt32),
        Err(E_NOINTERFACE)
    );
    assert_eq!(op.get_iids(), E_NOTIMPL);
    assert_eq!(op.get_trust_level(), E_NOTIMPL);
    assert_eq!(op.get_progress(), E_NOTIMPL);
    assert_eq!(op.put_progress(), E_NOTIMPL);
    assert_eq!(op.put_completed(Handler::Set), Ok(None));
    assert_eq!(op.get_completed(), (S_OK, true));
    assert_eq!(
        op.complete_async(CallbackOutput {
            hr: S_OK,
            value: Some(8)
        }),
        Completion::Done {
            invoked: Some(AsyncStatus::Completed)
        }
    );
    assert_eq!(op.get_results(), (S_OK, 8));
    assert_eq!(op.info_mut().close(), S_OK);
    assert_eq!(op.get_results(), (E_ILLEGAL_METHOD_CALL, 0));
    let buffer = Buffer::new(0);
    let (op, completion) = ReadOperation::start(CallbackOutput {
        hr: S_OK,
        value: Some(buffer.clone()),
    });
    assert_eq!(completion, Completion::Done { invoked: None });
    assert_eq!(
        op.runtime_class_name(),
        "Windows.Foundation.IAsyncOperationWithProgress`2<IBuffer,UInt32>\0"
    );
    assert!(op.get_results().1.unwrap().ptr_eq(&buffer));
    assert_eq!(
        op.query_interface(Interface::IUnknown),
        Ok(Interface::IAsyncOperationWithProgressBufferUInt32)
    );
}

#[test]
fn hresult_and_status_values() {
    // Wine include/winerror.h and ntstatus.h, asyncinfo.idl; async.c #define Closed 4.
    assert_eq!(S_OK, 0);
    assert_eq!(E_NOTIMPL as u32, 0x80004001);
    assert_eq!(E_NOINTERFACE as u32, 0x80004002);
    assert_eq!(E_POINTER as u32, 0x80004003);
    assert_eq!(E_INVALIDARG as u32, 0x80070057);
    assert_eq!(E_ILLEGAL_STATE_CHANGE as u32, 0x8000000d);
    assert_eq!(E_ILLEGAL_METHOD_CALL as u32, 0x8000000e);
    assert_eq!(RO_E_CLOSED as u32, 0x80000013);
    assert_eq!(E_ILLEGAL_DELEGATE_ASSIGNMENT as u32, 0x80000018);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x80040111);
    assert_eq!(HRESULT_ERROR_DISK_FULL as u32, 0x80070070);
    assert_eq!(STATUS_PENDING, 0x103);
    assert!(!failed(S_OK));
    assert!(!failed(STATUS_PENDING));
    assert!(failed(E_INVALIDARG));
    assert_eq!(
        [
            AsyncStatus::Started as u32,
            AsyncStatus::Completed as u32,
            AsyncStatus::Canceled as u32,
            AsyncStatus::Error as u32,
            AsyncStatus::Closed as u32
        ],
        [0, 1, 2, 3, 4]
    );
}
