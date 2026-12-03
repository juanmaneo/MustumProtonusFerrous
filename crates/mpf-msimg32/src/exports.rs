/// How `dlls/msimg32/msimg32.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// An ordinary `stdcall` function from `msimg32_main.c`, ported as [`crate::v_set_ddrawflag`].
    CFunction,
    /// `@ stdcall` forwarder: the loader resolves the name in another module, so msimg32 has no code.
    Forward {
        module: &'static str,
        function: &'static str,
    },
    /// `@ stdcall -private`: the name is implemented by the module's `DllMain`, ported as
    /// [`crate::dll_main`].
    Private { implementation: &'static str },
}

const DDRAWFLAG_NAME: &str = "vSetDdrawflag";

/// The `msimg32.spec` export table, in spec order.
pub const EXPORTS: [(&str, ExportKind); 5] = [
    (DDRAWFLAG_NAME, ExportKind::CFunction),
    (
        "AlphaBlend",
        ExportKind::Forward {
            module: "gdi32",
            function: "GdiAlphaBlend",
        },
    ),
    (
        "DllInitialize",
        ExportKind::Private {
            implementation: "DllMain",
        },
    ),
    (
        "GradientFill",
        ExportKind::Forward {
            module: "gdi32",
            function: "GdiGradientFill",
        },
    ),
    (
        "TransparentBlt",
        ExportKind::Forward {
            module: "gdi32",
            function: "GdiTransparentBlt",
        },
    ),
];

/// The explicit ordinal `msimg32.spec` gives `name` (`1 stdcall vSetDdrawflag()`), or `None`
/// for names with automatic (`@`) ordinals or that are not exported.
pub fn explicit_export_ordinal(name: &str) -> Option<u16> {
    (name == DDRAWFLAG_NAME).then_some(1)
}

/// The export winebuild assigns `ordinal`, or `None` when no export has it.
///
/// `assign_ordinals` in `tools/winebuild/parser.c` keeps the explicit ordinal 1 of
/// `vSetDdrawflag`, then gives the `@` entries the next free ordinals in spec order (2..=5).
/// Because the explicit entry comes first, ordinal `n` is entry `n - 1` of [`EXPORTS`].
pub fn export_by_ordinal(ordinal: u16) -> Option<(&'static str, ExportKind)> {
    let index = usize::from(ordinal.checked_sub(1)?);
    EXPORTS.get(index).copied()
}

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}
