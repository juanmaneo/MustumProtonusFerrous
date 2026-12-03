/// One forwarded export from `dlls/dpnlobby/dpnlobby.spec`.
///
/// Every entry in this crate's table is a forward, so the target is represented as separate DLL
/// and symbol fields rather than an opaque function pointer or an unchecked string lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forwarder {
    /// The name visible in `dpnlobby.dll`.
    pub name: &'static str,
    /// The ordinal assigned by `winebuild`; the spec entry does not spell one out.
    pub ordinal: u16,
    /// The number of pointer arguments in the source `stdcall` declaration.
    pub pointer_args: u32,
    /// The target DLL name, without the `.dll` suffix.
    pub target_dll: &'static str,
    /// The named export resolved from `target_dll`.
    pub target_name: &'static str,
}

/// Compatibility name for a spec export; the only export in this DLL is a forwarder.
pub type Export = Forwarder;

/// The complete forwarder table in spec order.
pub const FORWARDS: [Forwarder; 1] = [Forwarder {
    name: "DirectPlay8LobbyCreate",
    ordinal: 1,
    pointer_args: 3,
    target_dll: "dpnet",
    target_name: "DirectPlay8Create",
}];

/// The export table, retained as a slice for callers that model spec exports generically.
pub const EXPORTS: &[Export] = &FORWARDS;

/// The forwarder named `name`, or `None` when the DLL does not export it. Names match exactly.
pub fn forwarder_by_name(name: &str) -> Option<&'static Forwarder> {
    FORWARDS.iter().find(|forwarder| forwarder.name == name)
}

/// The forwarder at `ordinal`, or `None` when the DLL does not export that ordinal.
pub fn forwarder_by_ordinal(ordinal: u16) -> Option<&'static Forwarder> {
    FORWARDS
        .iter()
        .find(|forwarder| forwarder.ordinal == ordinal)
}

/// Compatibility lookup by exported name.
pub fn export_by_name(name: &str) -> Option<&'static Export> {
    forwarder_by_name(name)
}

/// Compatibility lookup by exported ordinal.
pub fn export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    forwarder_by_ordinal(ordinal)
}

impl Forwarder {
    /// The forwarder string stored in the PE export address table.
    pub fn forwarder_string(&self) -> String {
        format!("{}.{}", self.target_dll, self.target_name)
    }

    /// `winebuild` treats this typed table entry as a forward.
    pub const fn is_forward(&self) -> bool {
        true
    }

    /// The `.def` export line for the entry: `name[@N]=target @ordinal`.
    ///
    /// `winebuild` writes the i386 stdcall `@N` decoration unless `kill_at` is set. On other
    /// targets, or when `kill_at` is set, the exported name is undecorated.
    pub fn def_line(&self, i386: bool, kill_at: bool) -> String {
        let decorated = if i386 && !kill_at {
            format!("{}@{}", self.name, self.pointer_args * 4)
        } else {
            self.name.to_string()
        };
        format!(
            "{}={} @{}",
            decorated,
            self.forwarder_string(),
            self.ordinal
        )
    }
}
