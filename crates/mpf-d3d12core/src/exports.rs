use crate::stub::{d3d12_get_interface, d3d12_sdk_version, StubException};

/// The `d3d12core.spec` named exports, in spec order. Both entries are `@ stub`.
pub const EXPORTS: [&str; 2] = ["D3D12GetInterface", "D3D12SDKVersion"];

/// The Wine-built x86-64 DLL assigns sequential ordinals to these spec entries.
/// This array is parallel to [`EXPORTS`]; verified against the oracle PE export table.
pub const EXPORT_ORDINALS: [u16; 2] = [1, 2];

/// The record that calling the export `name` raises, or `None` when the spec does not export it.
/// Names are case-sensitive.
pub fn export_stub(name: &str) -> Option<StubException> {
    match name {
        "D3D12GetInterface" => Some(d3d12_get_interface()),
        "D3D12SDKVersion" => Some(d3d12_sdk_version()),
        _ => None,
    }
}

/// The stub record for a named export's ordinal, or `None` when no export has that ordinal.
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException> {
    let index = EXPORT_ORDINALS
        .iter()
        .position(|&export_ordinal| export_ordinal == ordinal)?;
    export_stub(EXPORTS.get(index)?)
}
