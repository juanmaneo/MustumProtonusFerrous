use crate::args::{parse_win32_arg, ArgType};

/// The `@ stdcall` entries of `dlls/icmp/icmp.spec`, in spec order.
pub const ICMP_SPEC: [&str; 8] = [
    "@ stdcall IcmpCloseHandle(ptr) iphlpapi.IcmpCloseHandle",
    "@ stdcall IcmpCreateFile() iphlpapi.IcmpCreateFile",
    "@ stdcall IcmpParseReplies(ptr long) iphlpapi.IcmpParseReplies",
    "@ stdcall IcmpSendEcho2(ptr ptr ptr ptr long ptr long ptr ptr long long) iphlpapi.IcmpSendEcho2",
    "@ stdcall IcmpSendEcho(ptr long ptr long ptr ptr long long) iphlpapi.IcmpSendEcho",
    "@ stdcall do_echo_rep() iphlpapi.do_echo_rep",
    "@ stdcall do_echo_req() iphlpapi.do_echo_req",
    "@ stdcall register_icmp() iphlpapi.register_icmp",
];

/// The module and symbol named by a PE forwarder string such as `iphlpapi.IcmpCreateFile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForwardTarget<'a> {
    pub module: &'a str,
    pub symbol: &'a str,
}

/// Splits a forwarder string at its first period, preserving any later periods in the symbol.
pub fn parse_forward_target(forward: &str) -> Option<ForwardTarget<'_>> {
    let (module, symbol) = forward.split_once('.')?;
    if module.is_empty() || symbol.is_empty() || forward.contains(char::is_whitespace) {
        return None;
    }
    Some(ForwardTarget { module, symbol })
}

/// One export-table entry: its name, ordinal, declared argument types and forward target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export<'a> {
    pub name: &'a str,
    pub ordinal: u16,
    pub args: Vec<ArgType>,
    pub forward: &'a str,
}

impl<'a> Export<'a> {
    /// Returns the module and symbol components of this entry's forwarder, if well-formed.
    pub fn forward_target(&self) -> Option<ForwardTarget<'a>> {
        parse_forward_target(self.forward)
    }
}

/// Parses an `@ stdcall Name(args) module.Function` line as winebuild does for a forward, and
/// gives it `ordinal`. Returns `None` for a line that winebuild would not export as a forward:
/// another calling convention, a code entry point, an unknown or 16-bit-only argument type, or
/// a syntax error.
pub fn parse_stdcall_forward(line: &str, ordinal: u16) -> Option<Export<'_>> {
    let rest = line
        .trim()
        .strip_prefix('@')?
        .strip_prefix(char::is_whitespace)?;
    let rest = rest
        .trim_start()
        .strip_prefix("stdcall")?
        .strip_prefix(char::is_whitespace)?;
    let (name, rest) = rest.split_once('(')?;
    let (args, target) = rest.split_once(')')?;
    let (name, target) = (name.trim(), target.trim());
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    if !target.contains('.') || target.contains(char::is_whitespace) {
        return None;
    }
    let args = args
        .split_whitespace()
        .map(parse_win32_arg)
        .collect::<Option<Vec<_>>>()?;
    Some(Export {
        name,
        ordinal,
        args,
        forward: target,
    })
}

/// The DLL name declared by `dlls/icmp/Makefile.in` and verified in the oracle PE.
pub const ICMP_DLL_NAME: &str = "icmp.dll";

/// Winebuild's default ordinal base for the entries in `icmp.spec`.
pub const ICMP_ORDINAL_BASE: u16 = 1;

/// Number of entries in the icmp forwarder table.
pub const ICMP_EXPORT_COUNT: usize = ICMP_SPEC.len();

/// The export table of icmp.spec. Winebuild numbers entries that name no ordinal from
/// [`ICMP_ORDINAL_BASE`] in spec order.
pub fn exports() -> Vec<Export<'static>> {
    ICMP_SPEC
        .into_iter()
        .enumerate()
        .filter_map(|(index, line)| parse_stdcall_forward(line, ICMP_ORDINAL_BASE + index as u16))
        .collect()
}

/// Looks up an export by its exact, case-sensitive PE name.
pub fn export_by_name(name: &str) -> Option<Export<'static>> {
    exports().into_iter().find(|export| export.name == name)
}

/// Looks up an export by its PE ordinal, not by its zero-based table index.
pub fn export_by_ordinal(ordinal: u16) -> Option<Export<'static>> {
    exports()
        .into_iter()
        .find(|export| export.ordinal == ordinal)
}
