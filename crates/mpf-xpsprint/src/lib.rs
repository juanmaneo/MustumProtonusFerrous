//! Build-contract subset of Wine `dlls/xpsprint`; runtime behavior is not reimplemented.
pub const MODULE: &str = "xpsprint.dll";
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 0;

/// Exported XPS print entry points that Wine declares as stubs.
pub const STUB_EXPORTS: [&str; 2] = ["StartXpsPrintJob1", "StartXpsPrintJob"];
