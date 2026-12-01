//! Build-contract subset of Wine `dlls/winsqlite3`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winsqlite3.dll";
pub const IMPORTS: &str = "$(SQLITE3_PE_LIBS)";
pub const EXPORT_DECLARATIONS: usize = 296;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 0;

/// Kind of a public winsqlite3 export exercised by Wine's winsqlite3 test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqliteExportKind {
    /// A callable SQLite C API symbol declared as a function in the spec.
    Function,
    /// An exported SQLite global declared with `@ extern` in the spec.
    Data,
}

/// Maps a winsqlite3.dll export to the matching symbol in its SQLite implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SqliteExport {
    pub export_name: &'static str,
    pub sqlite_symbol: &'static str,
    pub kind: SqliteExportKind,
}

/// The symbols Wine's DLL test resolves dynamically, mapped to their SQLite implementation names.
///
/// The generated spec exports SQLite's C API under the same names; `sqlite3_version` is the
/// exception in kind, as it is exported data rather than a callable function.
pub const SQLITE_EXPORTS: [SqliteExport; 4] = [
    SqliteExport {
        export_name: "sqlite3_open",
        sqlite_symbol: "sqlite3_open",
        kind: SqliteExportKind::Function,
    },
    SqliteExport {
        export_name: "sqlite3_exec",
        sqlite_symbol: "sqlite3_exec",
        kind: SqliteExportKind::Function,
    },
    SqliteExport {
        export_name: "sqlite3_close",
        sqlite_symbol: "sqlite3_close",
        kind: SqliteExportKind::Function,
    },
    SqliteExport {
        export_name: "sqlite3_version",
        sqlite_symbol: "sqlite3_version",
        kind: SqliteExportKind::Data,
    },
];

/// Returns the SQLite implementation symbol backing a tested winsqlite3 export.
/// Export names are case-sensitive, as with `GetProcAddress`.
pub fn sqlite_export(export_name: &str) -> Option<SqliteExport> {
    SQLITE_EXPORTS
        .iter()
        .find(|export| export.export_name == export_name)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winsqlite3.dll");
        assert_eq!(IMPORTS, "$(SQLITE3_PE_LIBS)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (296, 2, 0)
        );
    }

    #[test]
    fn tested_exports_resolve_to_the_matching_sqlite_symbols() {
        for (name, kind) in [
            ("sqlite3_open", SqliteExportKind::Function),
            ("sqlite3_exec", SqliteExportKind::Function),
            ("sqlite3_close", SqliteExportKind::Function),
            ("sqlite3_version", SqliteExportKind::Data),
        ] {
            assert_eq!(
                sqlite_export(name),
                Some(SqliteExport {
                    export_name: name,
                    sqlite_symbol: name,
                    kind,
                })
            );
        }
    }

    #[test]
    fn export_lookup_is_case_sensitive_and_rejects_unmapped_symbols() {
        assert_eq!(sqlite_export("SQLITE3_OPEN"), None);
        assert_eq!(sqlite_export("sqlite3_prepare_v2"), None);
    }
}
