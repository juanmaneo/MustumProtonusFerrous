//! Explicit, source-grounded entries from Wine's `dlls/msvcrtd/msvcrtd.spec`.
//!
//! The spec mostly inherits same-named implementations from `../msvcrt`. This
//! table intentionally covers the debug runtime surface and representative
//! aliases/forwarders; it is not a transcription of all 794 declarations.

/// How Wine resolves a modeled export from `msvcrtd.dll`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    /// Implemented in `msvcrtd` or inherited under the same name from `msvcrt`.
    Local,
    /// Declared with `@ stub` in Wine's spec.
    Stub,
    /// Uses another implementation symbol from the shared runtime.
    Alias(&'static str),
    /// Forwarded by the spec to a symbol in another DLL.
    Forward {
        module: &'static str,
        symbol: &'static str,
    },
}

/// A named export and its Wine spec resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    pub target: ExportTarget,
}

macro_rules! local {
    ($name:literal) => {
        Export {
            name: $name,
            target: ExportTarget::Local,
        }
    };
}

macro_rules! stub {
    ($name:literal) => {
        Export {
            name: $name,
            target: ExportTarget::Stub,
        }
    };
}

macro_rules! alias {
    ($name:literal => $target:literal) => {
        Export {
            name: $name,
            target: ExportTarget::Alias($target),
        }
    };
}

macro_rules! forward {
    ($name:literal => $module:literal . $symbol:literal) => {
        Export {
            name: $name,
            target: ExportTarget::Forward {
                module: $module,
                symbol: $symbol,
            },
        }
    };
}

/// Modeled Wine spec entries in declaration order.
pub static EXPORTS: &[Export] = &[
    local!("_CrtCheckMemory"),
    local!("_CrtDbgReport"),
    local!("_CrtDumpMemoryLeaks"),
    local!("_CrtSetBreakAlloc"),
    local!("_CrtSetDbgFlag"),
    local!("_CrtSetDumpClient"),
    local!("_CrtSetReportHook"),
    local!("_CrtSetReportMode"),
    stub!("_CrtDbgBreak"),
    stub!("_CrtDoForAllClientObjects"),
    stub!("_CrtIsMemoryBlock"),
    stub!("_CrtIsValidHeapPointer"),
    stub!("_CrtIsValidPointer"),
    stub!("_CrtMemCheckpoint"),
    stub!("_CrtMemDifference"),
    stub!("_CrtMemDumpAllObjectsSince"),
    stub!("_CrtMemDumpStatistics"),
    stub!("_CrtSetAllocHook"),
    stub!("_CrtSetDbgBlockType"),
    stub!("_CrtSetReportFile"),
    local!("_crtAssertBusy"),
    local!("_crtBreakAlloc"),
    local!("_crtDbgFlag"),
    local!("__p__crtAssertBusy"),
    local!("__p__crtBreakAlloc"),
    local!("__p__crtDbgFlag"),
    stub!("__p__fileinfo"),
    stub!("__p__mbcasemap"),
    stub!("_getsystime"),
    stub!("_heapused"),
    stub!("_inp"),
    stub!("_inpd"),
    stub!("_inpw"),
    stub!("_ismbbalnum"),
    stub!("_ismbbalpha"),
    stub!("_ismbbgraph"),
    stub!("_ismbbkalnum"),
    stub!("_ismbbkprint"),
    stub!("_ismbbkpunct"),
    stub!("_ismbbprint"),
    stub!("_ismbbpunct"),
    stub!("_mbsncoll"),
    stub!("_mbsnicoll"),
    stub!("_outp"),
    stub!("_outpd"),
    stub!("_outpw"),
    stub!("_setsystime"),
    alias!("_calloc_dbg" => "calloc"),
    alias!("_expand_dbg" => "_expand"),
    alias!("_free_dbg" => "free"),
    alias!("_malloc_dbg" => "malloc"),
    alias!("_msize_dbg" => "_msize"),
    alias!("_realloc_dbg" => "realloc"),
    alias!("__p__iob" => "__iob_func"),
    alias!("_fstat" => "_fstat32"),
    alias!("_fstati64" => "_fstat32i64"),
    alias!("_ftime" => "_ftime32"),
    alias!("_futime" => "_futime32"),
    alias!("_mbsdup" => "_strdup"),
    alias!("_stat" => "_stat32"),
    alias!("_stati64" => "_stat32i64"),
    alias!("_strcmpi" => "_stricmp"),
    alias!("_utime" => "_utime32"),
    alias!("_wctime" => "_wctime32"),
    alias!("_wstat" => "_wstat32"),
    alias!("_wstati64" => "_wstat32i64"),
    alias!("_wutime" => "_wutime32"),
    alias!("putwc" => "fputwc"),
    alias!("putwchar" => "_fputwchar"),
    forward!("__threadhandle" => "kernel32" . "GetCurrentThread"),
    forward!("__threadid" => "kernel32" . "GetCurrentThreadId"),
    forward!("_getdrives" => "kernel32" . "GetLogicalDrives"),
];

/// Resolve a modeled `msvcrtd.dll` export exactly as classified by the Wine spec.
///
/// Export names are case-sensitive. `None` means this crate does not model the
/// name; it does not imply that Wine's complete 794-entry spec lacks the export.
pub fn resolve_export_target(name: &str) -> Option<ExportTarget> {
    EXPORTS
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.target)
}
