use mpf_xpssvcs::{BUILD_INPUTS, EXPORT_DECLARATIONS, MODULE, STUB_DECLARATIONS, STUB_EXPORTS};

#[test]
fn exports_match_wine_stub_declarations() {
    assert_eq!(MODULE, "xpssvcs.dll", "module name should match Wine");
    assert_eq!(
        STUB_EXPORTS,
        [
            "CreateContainerConsumer",
            "CreateContainerProducer",
            "CreateReachPackageReceiver",
            "CreateReachPackageSender",
            "CreateSeekableBuffer",
            "CreateStreamReceiverOnFileHandle",
            "CreateStreamSenderOnFileHandle",
            "CreateStreamSenderOnIStream",
            "DDLogHelper",
        ],
        "stub exports should match the Wine .spec declarations in order",
    );
}

#[test]
fn declaration_counts_match_spec_and_makefile() {
    // xpssvcs.spec has nine `@ stub` lines; Makefile.in lists no SOURCES.
    assert_eq!(EXPORT_DECLARATIONS, 9);
    assert_eq!(STUB_DECLARATIONS, 9);
    assert_eq!(BUILD_INPUTS, 0);
}
