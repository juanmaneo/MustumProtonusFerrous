//! Integration tests for Wine-compatible file disposition state.

use mpf_ntdll::file::{
    set_disposition_information, DispositionObject, DispositionState, FileError, DELETE,
    FILE_DISPOSITION_DELETE, FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_ON_CLOSE,
    FILE_DISPOSITION_POSIX_SEMANTICS,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_DENIED, STATUS_CANNOT_DELETE, STATUS_DIRECTORY_NOT_EMPTY,
    STATUS_OBJECT_TYPE_MISMATCH,
};

#[test]
fn file_disposition_tracks_wine_effective_close_flags() {
    let initial = DispositionState {
        delete_on_close: true,
        disposition_flags: FILE_DISPOSITION_DELETE,
    };
    let explicit_delete = set_disposition_information(
        initial,
        DELETE,
        DispositionObject::File { read_only: false },
        false,
        FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS,
    );
    let explicitly_marked = DispositionState {
        delete_on_close: true,
        disposition_flags: FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS,
    };
    assert_eq!(explicit_delete, Ok(explicitly_marked));

    let clear_disposition = set_disposition_information(
        explicitly_marked,
        DELETE,
        DispositionObject::File { read_only: false },
        false,
        0,
    );
    assert_eq!(clear_disposition, Ok(initial));

    let clear_delete_on_close = set_disposition_information(
        initial,
        DELETE,
        DispositionObject::File { read_only: false },
        false,
        FILE_DISPOSITION_ON_CLOSE,
    );
    assert_eq!(
        clear_delete_on_close,
        Ok(DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        })
    );

    let posix_without_delete = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::File { read_only: false },
        false,
        FILE_DISPOSITION_POSIX_SEMANTICS,
    );
    assert_eq!(
        posix_without_delete,
        Ok(DispositionState {
            delete_on_close: false,
            disposition_flags: FILE_DISPOSITION_POSIX_SEMANTICS,
        })
    );
}

#[test]
fn file_disposition_checks_wine_access_and_object_errors() {
    let no_access = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        0,
        DispositionObject::File { read_only: false },
        false,
        0,
    );
    assert_eq!(no_access, Err(FileError::AccessDenied));
    assert_eq!(
        no_access.err().map(FileError::status),
        Some(STATUS_ACCESS_DENIED)
    );

    let mapped_file = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::File { read_only: false },
        true,
        FILE_DISPOSITION_DELETE,
    );
    assert_eq!(mapped_file, Err(FileError::CannotDelete));
    assert_eq!(
        mapped_file.err().map(FileError::status),
        Some(STATUS_CANNOT_DELETE)
    );

    let read_only = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::File { read_only: true },
        false,
        FILE_DISPOSITION_DELETE,
    );
    assert_eq!(read_only, Err(FileError::CannotDelete));

    let ignored_read_only = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::File { read_only: true },
        false,
        FILE_DISPOSITION_DELETE | FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE,
    );
    assert_eq!(
        ignored_read_only,
        Ok(DispositionState {
            delete_on_close: false,
            disposition_flags: FILE_DISPOSITION_DELETE,
        })
    );

    let nonempty_directory = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::Directory { empty: false },
        false,
        FILE_DISPOSITION_DELETE,
    );
    assert_eq!(nonempty_directory, Err(FileError::DirectoryNotEmpty));
    assert_eq!(
        nonempty_directory.err().map(FileError::status),
        Some(STATUS_DIRECTORY_NOT_EMPTY)
    );

    let special_object = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::Other,
        false,
        FILE_DISPOSITION_DELETE,
    );
    assert_eq!(special_object, Err(FileError::ObjectTypeMismatch));
    assert_eq!(
        special_object.err().map(FileError::status),
        Some(STATUS_OBJECT_TYPE_MISMATCH)
    );

    let special_object_clear = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::Other,
        false,
        0,
    );
    assert_eq!(special_object_clear, Err(FileError::ObjectTypeMismatch));

    let empty_directory = set_disposition_information(
        DispositionState {
            delete_on_close: false,
            disposition_flags: 0,
        },
        DELETE,
        DispositionObject::Directory { empty: true },
        false,
        FILE_DISPOSITION_DELETE,
    );
    assert_eq!(
        empty_directory,
        Ok(DispositionState {
            delete_on_close: false,
            disposition_flags: FILE_DISPOSITION_DELETE,
        })
    );
}
