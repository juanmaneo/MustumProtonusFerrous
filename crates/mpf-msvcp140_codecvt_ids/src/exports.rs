/// The `locale_id` type in Wine's `dlls/msvcp140_codecvt_ids/main.c`.
///
/// `size_t` is represented by the target's native pointer-sized `usize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocaleId {
    pub id: usize,
}

/// One `@ extern` export from `msvcp140_codecvt_ids.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocaleIdExport {
    pub ordinal: u16,
    pub name: &'static str,
    /// The C data symbol referenced by the export definition.
    pub symbol: &'static str,
    /// All entries in this DLL export data, rather than a function.
    pub data: bool,
    /// `main.c` initializes the exported storage to zero.
    pub initial: LocaleId,
}

/// All exports from Wine's spec, in source order.
pub static EXPORTS: [LocaleIdExport; 4] = [
    LocaleIdExport {
        ordinal: 1,
        name: "?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A",
        symbol: "codecvt_char16_id",
        data: true,
        initial: LocaleId { id: 0 },
    },
    LocaleIdExport {
        ordinal: 2,
        name: "?id@?$codecvt@_S_QU_Mbstatet@@@std@@2V0locale@2@A",
        symbol: "codecvt_char16_char8_id",
        data: true,
        initial: LocaleId { id: 0 },
    },
    LocaleIdExport {
        ordinal: 3,
        name: "?id@?$codecvt@_UDU_Mbstatet@@@std@@2V0locale@2@A",
        symbol: "codecvt_char32_id",
        data: true,
        initial: LocaleId { id: 0 },
    },
    LocaleIdExport {
        ordinal: 4,
        name: "?id@?$codecvt@_U_QU_Mbstatet@@@std@@2V0locale@2@A",
        symbol: "codecvt_char32_char8_id",
        data: true,
        initial: LocaleId { id: 0 },
    },
];

/// The export named `name`, or `None` when the spec does not export it. Names are case-sensitive
/// and must match the whole mangled name.
pub fn export_by_name(name: &str) -> Option<&'static LocaleIdExport> {
    EXPORTS.iter().find(|export| export.name == name)
}
