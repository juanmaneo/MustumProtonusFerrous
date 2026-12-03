//! The Wine `wmi.spec` forwarder inventory and safe alias lookups.

/// A forwarded declaration from `dlls/wmi/wmi.spec`.
///
/// `args` preserves the Wine spec's argument tokens; `ret64` is true for declarations marked
/// `-ret64`. The export itself is a loader forwarder and is never called by this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// Exported name in `wmi.dll`.
    pub name: &'static str,
    /// Export ordinal assigned by winebuild, verified against the PE export table.
    pub ordinal: u16,
    /// Space-separated argument tokens from the spec; empty for `()`.
    pub args: &'static str,
    /// Whether the spec declaration has the `-ret64` flag.
    pub ret64: bool,
    /// Full PE forwarder string, `advapi32.<symbol>`.
    pub forward: &'static str,
}

/// The parsed destination of a WMI export alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForwardTarget {
    /// Destination DLL as written in the Wine spec.
    pub dll: &'static str,
    /// Destination export name as written in the Wine spec.
    pub symbol: &'static str,
}

/// All 45 declarations of `dlls/wmi/wmi.spec`, in spec/export-table order.
pub const EXPORTS: [Export; 45] = [
    Export {
        name: "CloseTrace",
        ordinal: 1,
        args: "int64",
        ret64: false,
        forward: "advapi32.CloseTrace",
    },
    Export {
        name: "ControlTraceA",
        ordinal: 2,
        args: "int64 str ptr long",
        ret64: false,
        forward: "advapi32.ControlTraceA",
    },
    Export {
        name: "ControlTraceW",
        ordinal: 3,
        args: "int64 wstr ptr long",
        ret64: false,
        forward: "advapi32.ControlTraceW",
    },
    Export {
        name: "CreateTraceInstanceId",
        ordinal: 4,
        args: "long ptr",
        ret64: false,
        forward: "advapi32.CreateTraceInstanceId",
    },
    Export {
        name: "EnableTrace",
        ordinal: 5,
        args: "long long long ptr int64",
        ret64: false,
        forward: "advapi32.EnableTrace",
    },
    Export {
        name: "GetTraceEnableFlags",
        ordinal: 6,
        args: "int64",
        ret64: false,
        forward: "advapi32.GetTraceEnableFlags",
    },
    Export {
        name: "GetTraceEnableLevel",
        ordinal: 7,
        args: "int64",
        ret64: false,
        forward: "advapi32.GetTraceEnableLevel",
    },
    Export {
        name: "GetTraceLoggerHandle",
        ordinal: 8,
        args: "ptr",
        ret64: true,
        forward: "advapi32.GetTraceLoggerHandle",
    },
    Export {
        name: "OpenTraceA",
        ordinal: 9,
        args: "ptr",
        ret64: true,
        forward: "advapi32.OpenTraceA",
    },
    Export {
        name: "OpenTraceW",
        ordinal: 10,
        args: "ptr",
        ret64: true,
        forward: "advapi32.OpenTraceW",
    },
    Export {
        name: "ProcessTrace",
        ordinal: 11,
        args: "ptr long ptr ptr",
        ret64: false,
        forward: "advapi32.ProcessTrace",
    },
    Export {
        name: "QueryAllTracesA",
        ordinal: 12,
        args: "ptr long ptr",
        ret64: false,
        forward: "advapi32.QueryAllTracesA",
    },
    Export {
        name: "QueryAllTracesW",
        ordinal: 13,
        args: "ptr long ptr",
        ret64: false,
        forward: "advapi32.QueryAllTracesW",
    },
    Export {
        name: "RegisterTraceGuidsA",
        ordinal: 14,
        args: "ptr ptr ptr long ptr str str ptr",
        ret64: false,
        forward: "advapi32.RegisterTraceGuidsA",
    },
    Export {
        name: "RegisterTraceGuidsW",
        ordinal: 15,
        args: "ptr ptr ptr long ptr wstr wstr ptr",
        ret64: false,
        forward: "advapi32.RegisterTraceGuidsW",
    },
    Export {
        name: "RemoveTraceCallback",
        ordinal: 16,
        args: "ptr",
        ret64: false,
        forward: "advapi32.RemoveTraceCallback",
    },
    Export {
        name: "SetTraceCallback",
        ordinal: 17,
        args: "ptr ptr",
        ret64: false,
        forward: "advapi32.SetTraceCallback",
    },
    Export {
        name: "StartTraceA",
        ordinal: 18,
        args: "ptr str ptr",
        ret64: false,
        forward: "advapi32.StartTraceA",
    },
    Export {
        name: "StartTraceW",
        ordinal: 19,
        args: "ptr wstr ptr",
        ret64: false,
        forward: "advapi32.StartTraceW",
    },
    Export {
        name: "TraceEvent",
        ordinal: 20,
        args: "int64 ptr",
        ret64: false,
        forward: "advapi32.TraceEvent",
    },
    Export {
        name: "TraceEventInstance",
        ordinal: 21,
        args: "int64 ptr ptr ptr",
        ret64: false,
        forward: "advapi32.TraceEventInstance",
    },
    Export {
        name: "UnregisterTraceGuids",
        ordinal: 22,
        args: "int64",
        ret64: false,
        forward: "advapi32.UnregisterTraceGuids",
    },
    Export {
        name: "WmiCloseBlock",
        ordinal: 23,
        args: "",
        ret64: false,
        forward: "advapi32.WmiCloseBlock",
    },
    Export {
        name: "WmiDevInstToInstanceNameA",
        ordinal: 24,
        args: "",
        ret64: false,
        forward: "advapi32.WmiDevInstToInstanceNameA",
    },
    Export {
        name: "WmiDevInstToInstanceNameW",
        ordinal: 25,
        args: "",
        ret64: false,
        forward: "advapi32.WmiDevInstToInstanceNameW",
    },
    Export {
        name: "WmiEnumerateGuids",
        ordinal: 26,
        args: "",
        ret64: false,
        forward: "advapi32.WmiEnumerateGuids",
    },
    Export {
        name: "WmiExecuteMethodA",
        ordinal: 27,
        args: "",
        ret64: false,
        forward: "advapi32.WmiExecuteMethodA",
    },
    Export {
        name: "WmiExecuteMethodW",
        ordinal: 28,
        args: "",
        ret64: false,
        forward: "advapi32.WmiExecuteMethodW",
    },
    Export {
        name: "WmiFileHandleToInstanceNameA",
        ordinal: 29,
        args: "",
        ret64: false,
        forward: "advapi32.WmiFileHandleToInstanceNameA",
    },
    Export {
        name: "WmiFileHandleToInstanceNameW",
        ordinal: 30,
        args: "",
        ret64: false,
        forward: "advapi32.WmiFileHandleToInstanceNameW",
    },
    Export {
        name: "WmiFreeBuffer",
        ordinal: 31,
        args: "",
        ret64: false,
        forward: "advapi32.WmiFreeBuffer",
    },
    Export {
        name: "WmiMofEnumerateResourcesA",
        ordinal: 32,
        args: "",
        ret64: false,
        forward: "advapi32.WmiMofEnumerateResourcesA",
    },
    Export {
        name: "WmiMofEnumerateResourcesW",
        ordinal: 33,
        args: "",
        ret64: false,
        forward: "advapi32.WmiMofEnumerateResourcesW",
    },
    Export {
        name: "WmiNotificationRegistrationA",
        ordinal: 34,
        args: "",
        ret64: false,
        forward: "advapi32.WmiNotificationRegistrationA",
    },
    Export {
        name: "WmiNotificationRegistrationW",
        ordinal: 35,
        args: "",
        ret64: false,
        forward: "advapi32.WmiNotificationRegistrationW",
    },
    Export {
        name: "WmiOpenBlock",
        ordinal: 36,
        args: "",
        ret64: false,
        forward: "advapi32.WmiOpenBlock",
    },
    Export {
        name: "WmiQueryAllDataA",
        ordinal: 37,
        args: "",
        ret64: false,
        forward: "advapi32.WmiQueryAllDataA",
    },
    Export {
        name: "WmiQueryAllDataW",
        ordinal: 38,
        args: "",
        ret64: false,
        forward: "advapi32.WmiQueryAllDataW",
    },
    Export {
        name: "WmiQueryGuidInformation",
        ordinal: 39,
        args: "",
        ret64: false,
        forward: "advapi32.WmiQueryGuidInformation",
    },
    Export {
        name: "WmiQuerySingleInstanceA",
        ordinal: 40,
        args: "",
        ret64: false,
        forward: "advapi32.WmiQuerySingleInstanceA",
    },
    Export {
        name: "WmiQuerySingleInstanceW",
        ordinal: 41,
        args: "",
        ret64: false,
        forward: "advapi32.WmiQuerySingleInstanceW",
    },
    Export {
        name: "WmiSetSingleInstanceA",
        ordinal: 42,
        args: "",
        ret64: false,
        forward: "advapi32.WmiSetSingleInstanceA",
    },
    Export {
        name: "WmiSetSingleInstanceW",
        ordinal: 43,
        args: "",
        ret64: false,
        forward: "advapi32.WmiSetSingleInstanceW",
    },
    Export {
        name: "WmiSetSingleItemA",
        ordinal: 44,
        args: "",
        ret64: false,
        forward: "advapi32.WmiSetSingleItemA",
    },
    Export {
        name: "WmiSetSingleItemW",
        ordinal: 45,
        args: "",
        ret64: false,
        forward: "advapi32.WmiSetSingleItemW",
    },
];

/// Returns an export by exact, case-sensitive name.
pub fn export_by_name(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.name == name)
}

/// Returns an export by ordinal.
pub fn export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.ordinal == ordinal)
}

/// Safely resolves an export name to its loader-forwarder target; this does not invoke the API.
pub fn resolve_export(name: &str) -> Option<ForwardTarget> {
    let forward = export_by_name(name)?.forward;
    let (dll, symbol) = forward.split_once('.')?;
    Some(ForwardTarget { dll, symbol })
}

/// Safely resolves an export ordinal to its loader-forwarder target; this does not invoke the API.
pub fn resolve_export_by_ordinal(ordinal: u16) -> Option<ForwardTarget> {
    let forward = export_by_ordinal(ordinal)?.forward;
    let (dll, symbol) = forward.split_once('.')?;
    Some(ForwardTarget { dll, symbol })
}
