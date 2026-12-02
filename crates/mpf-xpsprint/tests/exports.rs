use mpf_xpsprint::{EXPORT_DECLARATIONS, MODULE, STUB_DECLARATIONS, STUB_EXPORTS};

#[test]
fn xps_print_job_exports_are_declared_as_stubs() {
    assert_eq!(MODULE, "xpsprint.dll", "module name should match Wine");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS),
        (5, 5),
        "all five declared exports should remain stubs"
    );
    assert_eq!(
        STUB_EXPORTS,
        ["StartXpsPrintJob1", "StartXpsPrintJob"],
        "Wine's XPS print entry points should both be stubs"
    );
}
