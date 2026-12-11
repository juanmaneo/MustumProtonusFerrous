use mpf_kernel32::file::{
    close_handle, create_file_w, read_file, set_file_pointer_ex, write_file, ERROR_INVALID_HANDLE,
    ERROR_INVALID_PARAMETER, ERROR_NEGATIVE_SEEK, ERROR_SUCCESS, FILE_BEGIN, FILE_CURRENT,
    FILE_END, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE,
};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path() -> (String, Vec<u16>) {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("mpf-k32-seek-{nonce}.txt"));
    let path = path
        .to_str()
        .expect("the temporary directory path should be valid UTF-8")
        .to_owned();
    let wide = path.encode_utf16().chain(std::iter::once(0)).collect();
    (path, wide)
}

#[test]
fn moves_from_begin_current_and_end_without_changing_file_data() {
    let (path, wide_path) = temp_path();
    let handle = create_file_w(&wide_path, GENERIC_READ | GENERIC_WRITE, true);
    assert_ne!(handle, INVALID_HANDLE_VALUE);
    assert_eq!(write_file(handle, b"original").unwrap(), 8);

    assert_eq!(set_file_pointer_ex(handle, 2, FILE_BEGIN), Ok(2));
    assert_eq!(set_file_pointer_ex(handle, 2, FILE_CURRENT), Ok(4));
    assert_eq!(set_file_pointer_ex(handle, -2, FILE_CURRENT), Ok(2));
    assert_eq!(set_file_pointer_ex(handle, -3, FILE_END), Ok(5));

    let mut tail = [0u8; 3];
    assert_eq!(read_file(handle, &mut tail).unwrap(), 3);
    assert_eq!(&tail, b"nal");
    assert_eq!(set_file_pointer_ex(handle, 4, FILE_END), Ok(12));
    assert_eq!(close_handle(handle), ERROR_SUCCESS);

    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn reports_invalid_handles_methods_and_negative_resulting_positions() {
    assert_eq!(
        set_file_pointer_ex(0xfeed, 0, FILE_BEGIN),
        Err(ERROR_INVALID_HANDLE)
    );
    assert_eq!(
        set_file_pointer_ex(0xfeed, 0, 3),
        Err(ERROR_INVALID_PARAMETER)
    );
    assert_eq!(
        set_file_pointer_ex(0xfeed, -1, FILE_BEGIN),
        Err(ERROR_NEGATIVE_SEEK)
    );

    let (path, wide_path) = temp_path();
    let handle = create_file_w(&wide_path, GENERIC_READ | GENERIC_WRITE, true);
    assert_ne!(handle, INVALID_HANDLE_VALUE);
    assert_eq!(write_file(handle, b"data").unwrap(), 4);

    assert_eq!(
        set_file_pointer_ex(handle, 0, 3),
        Err(ERROR_INVALID_PARAMETER)
    );
    assert_eq!(
        set_file_pointer_ex(handle, -1, FILE_BEGIN),
        Err(ERROR_NEGATIVE_SEEK)
    );
    assert_eq!(
        set_file_pointer_ex(handle, -5, FILE_CURRENT),
        Err(ERROR_NEGATIVE_SEEK)
    );

    // Failed moves do not disturb the current position.
    assert_eq!(set_file_pointer_ex(handle, 1, FILE_BEGIN), Ok(1));
    assert_eq!(
        set_file_pointer_ex(handle, -2, FILE_CURRENT),
        Err(ERROR_NEGATIVE_SEEK)
    );
    let mut byte = [0u8; 1];
    assert_eq!(read_file(handle, &mut byte).unwrap(), 1);
    assert_eq!(&byte, b"a");

    assert_eq!(close_handle(handle), ERROR_SUCCESS);
    assert_eq!(
        set_file_pointer_ex(handle, 0, FILE_BEGIN),
        Err(ERROR_INVALID_HANDLE)
    );

    std::fs::remove_file(path).unwrap();
}
