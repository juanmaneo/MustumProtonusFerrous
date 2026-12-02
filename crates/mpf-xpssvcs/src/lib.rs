//! Export-contract subset of Wine `dlls/xpssvcs`; runtime behavior is not reimplemented.
/// The DLL module name declared by Wine's `Makefile.in`.
pub const MODULE: &str = "xpssvcs.dll";
/// Function exports declared as stubs by Wine's `xpssvcs.spec`, in declaration order.
pub const STUB_EXPORTS: [&str; 9] = [
    "CreateContainerConsumer",
    "CreateContainerProducer",
    "CreateReachPackageReceiver",
    "CreateReachPackageSender",
    "CreateSeekableBuffer",
    "CreateStreamReceiverOnFileHandle",
    "CreateStreamSenderOnFileHandle",
    "CreateStreamSenderOnIStream",
    "DDLogHelper",
];
pub const EXPORT_DECLARATIONS: usize = STUB_EXPORTS.len();
pub const STUB_DECLARATIONS: usize = STUB_EXPORTS.len();
pub const BUILD_INPUTS: usize = 0;
