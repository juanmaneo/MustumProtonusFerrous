use crate::{stack_bytes, ArgKind};

/// The ordinal base `assign_ordinals` in `tools/winebuild/parser.c` picks when the spec gives no
/// explicit ordinal.
pub const ORDINAL_BASE: u16 = 1;

/// One `@ stdcall` line of `dlls/normaliz/normaliz.spec`. The line's target
/// `forward_module.forward_name` is the `kernel32` export that calls to `name` are forwarded to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    pub args: &'static [ArgKind],
    pub forward_module: &'static str,
    pub forward_name: &'static str,
}

/// The `normaliz.spec` export table, in spec order. Every entry is a forward.
pub const EXPORTS: [Export; 5] = [
    Export {
        name: "IdnToAscii",
        args: &[
            ArgKind::Long,
            ArgKind::Wstr,
            ArgKind::Long,
            ArgKind::Ptr,
            ArgKind::Long,
        ],
        forward_module: "kernel32",
        forward_name: "IdnToAscii",
    },
    Export {
        name: "IdnToNameprepUnicode",
        args: &[
            ArgKind::Long,
            ArgKind::Wstr,
            ArgKind::Long,
            ArgKind::Ptr,
            ArgKind::Long,
        ],
        forward_module: "kernel32",
        forward_name: "IdnToNameprepUnicode",
    },
    Export {
        name: "IdnToUnicode",
        args: &[
            ArgKind::Long,
            ArgKind::Wstr,
            ArgKind::Long,
            ArgKind::Ptr,
            ArgKind::Long,
        ],
        forward_module: "kernel32",
        forward_name: "IdnToUnicode",
    },
    Export {
        name: "IsNormalizedString",
        args: &[ArgKind::Long, ArgKind::Wstr, ArgKind::Long],
        forward_module: "kernel32",
        forward_name: "IsNormalizedString",
    },
    Export {
        name: "NormalizeString",
        args: &[
            ArgKind::Long,
            ArgKind::Wstr,
            ArgKind::Long,
            ArgKind::Ptr,
            ArgKind::Long,
        ],
        forward_module: "kernel32",
        forward_name: "NormalizeString",
    },
];

/// The export named `name`, or `None` when `normaliz.spec` does not export it. Names are
/// case-sensitive.
pub fn find_export(name: &str) -> Option<Export> {
    EXPORTS.iter().find(|export| export.name == name).copied()
}

/// The ordinal `winebuild` assigns to `name`: [`ORDINAL_BASE`] plus its position in spec order
/// (no spec line has an explicit ordinal). `None` when `name` is not exported.
pub fn ordinal(name: &str) -> Option<u16> {
    (ORDINAL_BASE..)
        .zip(EXPORTS.iter())
        .find(|(_, export)| export.name == name)
        .map(|(ordinal, _)| ordinal)
}

/// The export-name-table hint of `name`: its index when names are sorted bytewise
/// (`name_compare` in `tools/winebuild/parser.c`). `None` when `name` is not exported.
pub fn hint(name: &str) -> Option<u16> {
    find_export(name)?;
    Some(
        EXPORTS
            .iter()
            .filter(|export| export.name < name)
            .map(|_| 1u16)
            .sum(),
    )
}

/// The export whose ordinal is `ordinal`, or `None` when no export has it.
pub fn find_export_by_ordinal(ordinal: u16) -> Option<Export> {
    let index = usize::from(ordinal.checked_sub(ORDINAL_BASE)?);
    EXPORTS.get(index).copied()
}

/// The i386 PE stdcall-decorated name `name@N` from `get_abi_name`, or `None` when `name` is not
/// exported. This is a build-time spelling, not a name in the DLL's PE export table.
pub fn decorated_name(name: &str) -> Option<String> {
    find_export(name).map(|export| format!("{name}@{}", stack_bytes(export.args)))
}

/// The `(module, function)` that a call to `name` on `normaliz.dll` is forwarded to, or `None`
/// when `normaliz.dll` does not export `name`.
pub fn forward_target(name: &str) -> Option<(&'static str, &'static str)> {
    find_export(name).map(|export| (export.forward_module, export.forward_name))
}

/// The `(module, function)` that the specified ordinal is forwarded to, or `None` when the ordinal
/// is not exported by `normaliz.dll`.
pub fn forward_target_by_ordinal(ordinal: u16) -> Option<(&'static str, &'static str)> {
    find_export_by_ordinal(ordinal).map(|export| (export.forward_module, export.forward_name))
}

/// The PE forwarder string for `name` (`module.function`), or `None` when the name is not exported.
pub fn forwarder(name: &str) -> Option<String> {
    let (module, function) = forward_target(name)?;
    Some(format!("{module}.{function}"))
}

/// The PE forwarder string (`module.function`) for `ordinal`, or `None` when the ordinal is not
/// exported.
pub fn forwarder_by_ordinal(ordinal: u16) -> Option<String> {
    let (module, function) = forward_target_by_ordinal(ordinal)?;
    Some(format!("{module}.{function}"))
}
