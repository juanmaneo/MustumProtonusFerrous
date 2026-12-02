use mpf_xpssvcs::{MODULE, STUB_EXPORTS};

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
