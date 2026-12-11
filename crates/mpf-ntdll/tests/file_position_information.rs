//! Public integration tests for the `FilePositionInformation` model.

use mpf_ntdll::file::{query_position_information, set_position_information, FileState};
use mpf_ntdll::ntstatus::{
    STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER,
    STATUS_INVALID_PARAMETER_3, STATUS_SUCCESS,
};

#[test]
fn file_position_information_query_status_and_output() {
    let state = FileState {
        end_of_file: 128,
        position: 37,
    };

    let query = query_position_information(Some(state), 8);
    assert_eq!(query.current_byte_offset, Some(37));
    assert_eq!(query.information, 8);
    assert_eq!(query.status, STATUS_SUCCESS);

    let oversized = query_position_information(Some(state), 16);
    assert_eq!(oversized.current_byte_offset, Some(37));
    assert_eq!(oversized.information, 8);
    assert_eq!(oversized.status, STATUS_SUCCESS);

    let short_valid_handle = query_position_information(Some(state), 7);
    assert_eq!(short_valid_handle.current_byte_offset, None);
    assert_eq!(short_valid_handle.information, 0);
    assert_eq!(short_valid_handle.status, STATUS_INFO_LENGTH_MISMATCH);

    let short_invalid_handle = query_position_information(None, 7);
    assert_eq!(short_invalid_handle.current_byte_offset, None);
    assert_eq!(short_invalid_handle.information, 0);
    assert_eq!(short_invalid_handle.status, STATUS_INFO_LENGTH_MISMATCH);

    let invalid_handle = query_position_information(None, 8);
    assert_eq!(invalid_handle.current_byte_offset, None);
    assert_eq!(invalid_handle.information, 0);
    assert_eq!(invalid_handle.status, STATUS_INVALID_HANDLE);
}

#[test]
fn file_position_information_set_precedence_and_state() {
    let initial = FileState {
        end_of_file: 128,
        position: 37,
    };

    let invalid_handle = set_position_information(None, -1, 0);
    assert_eq!(invalid_handle.state, None);
    assert_eq!(invalid_handle.status, STATUS_INVALID_HANDLE);
    assert_eq!(invalid_handle.io_status, Some(STATUS_INVALID_HANDLE));
    assert_eq!(invalid_handle.information, None);

    let short_buffer = set_position_information(Some(initial), -1, 7);
    assert_eq!(short_buffer.state, Some(initial));
    assert_eq!(short_buffer.status, STATUS_INVALID_PARAMETER_3);
    assert_eq!(short_buffer.io_status, Some(STATUS_INVALID_PARAMETER_3));
    assert_eq!(short_buffer.information, Some(0));

    let negative_offset = set_position_information(Some(initial), -1, 8);
    assert_eq!(negative_offset.state, Some(initial));
    assert_eq!(negative_offset.status, STATUS_INVALID_PARAMETER);
    assert_eq!(negative_offset.io_status, Some(STATUS_INVALID_PARAMETER));
    assert_eq!(negative_offset.information, Some(0));

    let beyond_eof = set_position_information(Some(initial), 256, 16);
    assert_eq!(
        beyond_eof.state,
        Some(FileState {
            end_of_file: 128,
            position: 256,
        })
    );
    assert_eq!(beyond_eof.status, STATUS_SUCCESS);
    assert_eq!(beyond_eof.io_status, Some(STATUS_SUCCESS));
    assert_eq!(beyond_eof.information, Some(0));

    let zero_offset = set_position_information(beyond_eof.state, 0, 8);
    assert_eq!(
        zero_offset.state,
        Some(FileState {
            end_of_file: 128,
            position: 0,
        })
    );
    assert_eq!(zero_offset.status, STATUS_SUCCESS);
    assert_eq!(zero_offset.io_status, Some(STATUS_SUCCESS));
    assert_eq!(zero_offset.information, Some(0));
}
