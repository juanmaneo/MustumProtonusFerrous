use mpf_ntprint::{EnumMonitorError, MonitorInfo, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn owned_monitor_snapshot_enumerates_names_by_index() {
    let info = MonitorInfo::from_names(vec![wide("Local Port\0"), wide("USB Monitor")]);

    assert_eq!(info.len(), 2);
    assert!(!info.is_empty());
    assert_eq!(
        info.enum_monitor_name_call(0, 11)
            .expect("first monitor fits")
            .copied,
        wide("Local Port\0")
    );
    assert_eq!(
        info.enum_monitor_name_call(1, 12)
            .expect("second monitor fits")
            .copied,
        wide("USB Monitor\0")
    );
}

#[test]
fn monitor_snapshot_owns_names_and_reports_required_buffer_size() {
    let source_name = wide("Standard TCP/IP Port");
    let info = MonitorInfo::from_names(vec![source_name.clone()]);
    drop(source_name);

    let failure = info
        .enum_monitor_name_call(0, 20)
        .expect_err("the terminator also needs a WCHAR");
    assert_eq!(
        failure.error,
        EnumMonitorError::InsufficientBuffer { needed: 21 }
    );
    assert_eq!(failure.size, 21);
    assert_eq!(failure.error.win32_error(), ERROR_INSUFFICIENT_BUFFER);

    assert_eq!(
        info.enum_monitor_name_call(0, 21)
            .expect("exact required capacity fits")
            .copied,
        wide("Standard TCP/IP Port\0")
    );
}

#[test]
fn empty_snapshot_and_out_of_range_indexes_report_no_more_items() {
    let empty = MonitorInfo::from_names(Vec::new());
    assert!(empty.is_empty());
    assert_eq!(
        empty
            .enum_monitor_name_call(0, usize::MAX)
            .expect_err("empty snapshot has no entries")
            .error,
        EnumMonitorError::NoMoreItems
    );

    let info = MonitorInfo::from_names(vec![wide("Local Port")]);
    let failure = info
        .enum_monitor_name_call(1, 0)
        .expect_err("index is past the snapshot");
    assert_eq!(failure.error, EnumMonitorError::NoMoreItems);
    assert_eq!(failure.error.win32_error(), ERROR_NO_MORE_ITEMS);
    assert_eq!(failure.size, 0);
}
