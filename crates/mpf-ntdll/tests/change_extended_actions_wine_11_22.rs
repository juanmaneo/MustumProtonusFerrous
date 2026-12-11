//! Integration coverage for extended `FILE_ACTION_*` codes in Wine 11.22.
//!
//! Wine's `dlls/ntdll/unix/file.c` `read_changes_apc` writes the server event's
//! action directly into `FILE_NOTIFY_INFORMATION::Action`. The additional
//! values are defined by Wine's `include/winnt.h`.

use mpf_ntdll::change::{encode_notifications, ChangeError, FileAction, Notification};
use mpf_ntdll::ntstatus::NtStatus;

const STATUS_NOTIFY_ENUM_DIR: NtStatus = 0x0000_010C;

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let field = bytes.get(offset..offset.checked_add(4)?)?;
    let array: [u8; 4] = field.try_into().ok()?;
    Some(u32::from_le_bytes(array))
}

#[test]
fn wine_11_22_extended_change_actions_round_trip_and_short_buffer_errors() {
    let cases = [
        (FileAction::AddedStream, 6),
        (FileAction::RemovedStream, 7),
        (FileAction::ModifiedStream, 8),
        (FileAction::RemovedByDelete, 9),
        (FileAction::IdNotTunnelled, 10),
        (FileAction::TunnelledIdCollision, 11),
    ];

    let notifications: Vec<_> = cases
        .iter()
        .map(|(action, raw)| {
            assert_eq!(action.to_raw(), *raw);
            Notification::new(*action, "x").expect("one-character notification is valid")
        })
        .collect();

    let mut output = [0_u8; 96];
    let written = encode_notifications(&notifications, &mut output)
        .expect("the buffer holds all six action records");
    assert_eq!(written, 94, "the final record has no trailing padding");
    for (index, (_, action)) in cases.iter().enumerate() {
        let record_offset = index * 16;
        assert_eq!(
            read_u32(&output, record_offset + 4),
            Some(*action),
            "Wine's action code should be preserved in the record"
        );
        let next_offset = if index + 1 == cases.len() { 0 } else { 16 };
        assert_eq!(
            read_u32(&output, record_offset),
            Some(next_offset),
            "each record should keep the model's established layout"
        );
    }

    let mut short_output = [0xAA_u8; 93];
    let error = encode_notifications(&notifications, &mut short_output)
        .expect_err("93 bytes cannot hold the encoded records");
    assert_eq!(
        error,
        ChangeError::BufferTooSmall {
            needed: 94,
            available: 93,
        }
    );
    assert_eq!(
        error.status(),
        STATUS_NOTIFY_ENUM_DIR,
        "an insufficient output buffer requires a directory rescan"
    );
    assert!(
        short_output.iter().all(|byte| *byte == 0xAA),
        "a failed encode must not modify the output buffer"
    );
}
