#![forbid(unsafe_code)]

//! Safe metadata port of Wine's `dlls/wmi` forwarder-only DLL.
//!
//! `wmi.spec` declares 45 aliases into `advapi32`; the directory has no C sources. The crate
//! preserves every spec declaration and offers exact name/ordinal lookup, but does not call the
//! forwarded APIs. PE export inventory conformance is covered by `tests/pe_export_inventory.rs`.

mod exports;

pub use exports::{
    export_by_name, export_by_ordinal, resolve_export, resolve_export_by_ordinal, Export,
    ForwardTarget, EXPORTS,
};

/// DLL filename produced by the Wine build.
pub const MODULE: &str = "wmi.dll";
/// The DLL dependency and the module named by every export forwarder.
pub const IMPORTS: &str = "advapi32";
/// Number of export declarations in `wmi.spec`.
pub const EXPORT_DECLARATIONS: usize = 45;
/// This DLL has forwarders only and no `@ stub` exports.
pub const STUB_DECLARATIONS: usize = 0;
/// The only build source is `wmi.spec`; `Makefile.in` lists no C sources.
pub const BUILD_INPUTS: usize = 1;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wmi.dll");
        assert_eq!(IMPORTS, "advapi32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (45, 0, 1)
        );
    }
}
