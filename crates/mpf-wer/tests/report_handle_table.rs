use mpf_wer::{ReportHandleTable, E_INVALIDARG, S_OK};

#[test]
fn closes_registered_handles_once() {
    let mut reports = ReportHandleTable::new();
    let handle = reports.open_report();
    let other_handle = reports.open_report();

    assert_eq!(reports.close(Some(&handle)), S_OK);
    assert_eq!(reports.close(Some(&handle)), E_INVALIDARG);
    assert_eq!(reports.close(Some(&other_handle)), S_OK);
}

#[test]
fn rejects_null_and_handles_not_in_this_table() {
    let mut reports = ReportHandleTable::new();
    let mut other_reports = ReportHandleTable::new();
    let foreign_handle = other_reports.open_report();

    assert_eq!(reports.close(None), E_INVALIDARG);
    assert_eq!(reports.close(Some(&foreign_handle)), E_INVALIDARG);
    assert_eq!(other_reports.close(Some(&foreign_handle)), S_OK);
}
