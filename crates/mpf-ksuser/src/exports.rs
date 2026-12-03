use crate::stub::{
    ks_create_allocator, ks_create_clock, ks_create_pin, ks_create_topology_node, StubException,
};

/// A named export and its ordinal in the generated Wine PE export table.
#[derive(Clone, Copy)]
pub struct Export {
    pub name: &'static str,
    pub ordinal: u16,
    /// The helper returns the exception record raised by this `@ stub` export.
    pub stub: fn() -> StubException,
}

/// The `dlls/ksuser/ksuser.spec` export table, in spec order. The four `@` entries receive
/// ordinals 1 through 4 in the generated PE export table (verified against the x86_64 oracle DLL).
pub const EXPORTS: [Export; 4] = [
    Export {
        name: "KsCreateAllocator",
        ordinal: 1,
        stub: ks_create_allocator,
    },
    Export {
        name: "KsCreateClock",
        ordinal: 2,
        stub: ks_create_clock,
    },
    Export {
        name: "KsCreatePin",
        ordinal: 3,
        stub: ks_create_pin,
    },
    Export {
        name: "KsCreateTopologyNode",
        ordinal: 4,
        stub: ks_create_topology_node,
    },
];

/// The record that the named export `name` raises when called, or `None` when `ksuser.spec` does
/// not export it. Names are case-sensitive.
pub fn stub_for_export(name: &str) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.name == name)
        .map(|export| (export.stub)())
}

/// The record that the export at `ordinal` raises when called, or `None` when that ordinal is not
/// present in the generated export table.
pub fn stub_for_ordinal(ordinal: u16) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.ordinal == ordinal)
        .map(|export| (export.stub)())
}
