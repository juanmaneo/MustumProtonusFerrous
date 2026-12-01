//! Build-contract subset of Wine's `dlls/msvcr71`.
//!
//! Wine selects the shared `../msvcrt` implementation for this versioned CRT;
//! the runtime exports are not reimplemented in this metadata-only crate.

pub const MODULE: &str = "msvcr71.dll";
pub const PARENT_SOURCE: &str = "../msvcrt";
pub const ARCHITECTURE: &str = "i386";
pub const SPEC_EXPORT_DECLARATIONS: usize = 834;
pub const SPEC_STUB_DECLARATIONS: usize = 26;
pub const SOURCE_FILES: usize = 39;

/// Export names with explicit implementation targets in Wine's `msvcr71.spec`.
///
/// Targets are kept exactly as written in the spec. Module-qualified targets remain qualified;
/// other targets name implementations provided by the shared MSVCRT implementation.
pub const EXPORT_TARGETS: &[(&str, &str)] = &[
    (
        "??0__non_rtti_object@@QAE@ABV0@@Z",
        "__non_rtti_object_copy_ctor",
    ),
    ("??0__non_rtti_object@@QAE@PBD@Z", "__non_rtti_object_ctor"),
    ("??0bad_cast@@AAE@PBQBD@Z", "bad_cast_ctor"),
    ("??0bad_cast@@QAE@ABQBD@Z", "bad_cast_ctor"),
    ("??0bad_cast@@QAE@ABV0@@Z", "bad_cast_copy_ctor"),
    ("??0bad_cast@@QAE@PBD@Z", "bad_cast_ctor_charptr"),
    ("??0bad_typeid@@QAE@ABV0@@Z", "bad_typeid_copy_ctor"),
    ("??0bad_typeid@@QAE@PBD@Z", "bad_typeid_ctor"),
    ("??0exception@@QAE@ABQBD@Z", "exception_ctor"),
    ("??0exception@@QAE@ABV0@@Z", "exception_copy_ctor"),
    ("??0exception@@QAE@XZ", "exception_default_ctor"),
    ("??1__non_rtti_object@@UAE@XZ", "__non_rtti_object_dtor"),
    ("??1bad_cast@@UAE@XZ", "bad_cast_dtor"),
    ("??1bad_typeid@@UAE@XZ", "bad_typeid_dtor"),
    ("??1exception@@UAE@XZ", "exception_dtor"),
    ("??1type_info@@UAE@XZ", "type_info_dtor"),
    ("??2@YAPAXI@Z", "operator_new"),
    ("??3@YAXPAX@Z", "operator_delete"),
    (
        "??4__non_rtti_object@@QAEAAV0@ABV0@@Z",
        "__non_rtti_object_opequals",
    ),
    ("??4bad_cast@@QAEAAV0@ABV0@@Z", "bad_cast_opequals"),
    ("??4bad_typeid@@QAEAAV0@ABV0@@Z", "bad_typeid_opequals"),
    ("??4exception@@QAEAAV0@ABV0@@Z", "exception_opequals"),
    ("??8type_info@@QBEHABV0@@Z", "type_info_opequals_equals"),
    ("??9type_info@@QBEHABV0@@Z", "type_info_opnot_equals"),
    ("??_7__non_rtti_object@@6B@", "__non_rtti_object_vtable"),
    ("??_7bad_cast@@6B@", "bad_cast_vtable"),
    ("??_7bad_typeid@@6B@", "bad_typeid_vtable"),
    ("??_7exception@@6B@", "exception_vtable"),
    ("??_Fbad_cast@@QAEXXZ", "bad_cast_default_ctor"),
    ("??_Fbad_typeid@@QAEXXZ", "bad_typeid_default_ctor"),
    ("??_U@YAPAXI@Z", "operator_new"),
    ("??_V@YAXPAX@Z", "operator_delete"),
    ("?_query_new_handler@@YAP6AHI@ZXZ", "_query_new_handler"),
    ("?_query_new_mode@@YAHXZ", "_query_new_mode"),
    ("?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z", "_set_new_handler"),
    ("?_set_new_mode@@YAHH@Z", "_set_new_mode"),
    (
        "?_set_se_translator@@YAP6AXIPAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z",
        "_set_se_translator",
    ),
    ("?before@type_info@@QBEHABV1@@Z", "type_info_before"),
    ("?name@type_info@@QBEPBDXZ", "type_info_name"),
    ("?raw_name@type_info@@QBEPBDXZ", "type_info_raw_name"),
    ("?set_new_handler@@YAP6AXXZP6AXXZ@Z", "set_new_handler"),
    ("?set_terminate@@YAP6AXXZP6AXXZ@Z", "set_terminate"),
    ("?set_unexpected@@YAP6AXXZP6AXXZ@Z", "set_unexpected"),
    ("?swprintf@@YAHPAGIPBGZZ", "_snwprintf"),
    ("?swprintf@@YAHPA_WIPB_WZZ", "_snwprintf"),
    ("?terminate@@YAXXZ", "terminate"),
    ("?unexpected@@YAXXZ", "unexpected"),
    ("?vswprintf@@YAHPAGIPBGPAD@Z", "_vsnwprintf"),
    ("?vswprintf@@YAHPA_WIPB_WPAD@Z", "_vsnwprintf"),
    ("?what@exception@@UBEPBDXZ", "exception_what"),
    ("$I10_OUTPUT", "I10_OUTPUT"),
    ("_HUGE", "MSVCRT__HUGE"),
    ("__argc", "MSVCRT___argc"),
    ("__argv", "MSVCRT___argv"),
    ("__badioinfo", "MSVCRT___badioinfo"),
    ("__initenv", "MSVCRT___initenv"),
    ("__lc_codepage", "MSVCRT___lc_codepage"),
    ("__lc_collate_cp", "MSVCRT___lc_collate_cp"),
    ("__lc_handle", "MSVCRT___lc_handle"),
    ("__mb_cur_max", "MSVCRT___mb_cur_max"),
    ("__p__iob", "__iob_func"),
    ("__pioinfo", "MSVCRT___pioinfo"),
    ("__setlc_active", "MSVCRT___setlc_active"),
    ("__threadhandle", "kernel32.GetCurrentThread"),
    ("__threadid", "kernel32.GetCurrentThreadId"),
    (
        "__unguarded_readlc_active",
        "MSVCRT___unguarded_readlc_active",
    ),
    ("__wargv", "MSVCRT___wargv"),
    ("__winitenv", "MSVCRT___winitenv"),
    ("_abnormal_termination", "__intrinsic_abnormal_termination"),
    ("_acmdln", "MSVCRT__acmdln"),
    ("_adjust_fdiv", "MSVCRT__adjust_fdiv"),
    ("_commode", "MSVCRT__commode"),
    ("_copysign", "copysign"),
    ("_daylight", "MSVCRT___daylight"),
    ("_dstbias", "MSVCRT__dstbias"),
    ("_environ", "MSVCRT__environ"),
    ("_fmode", "MSVCRT__fmode"),
    ("_fstat", "_fstat32"),
    ("_fstati64", "_fstat32i64"),
    ("_ftime", "_ftime32"),
    ("_futime", "_futime32"),
    ("_getdrives", "kernel32.GetLogicalDrives"),
    ("_iob", "MSVCRT__iob"),
    ("_logb", "logb"),
    ("_longjmpex", "longjmp"),
    ("_lrotl", "MSVCRT__lrotl"),
    ("_lrotr", "MSVCRT__lrotr"),
    ("_mbctype", "MSVCRT_mbctype"),
    ("_mbsdup", "_strdup"),
    ("_nextafter", "nextafter"),
    ("_osplatform", "MSVCRT__osplatform"),
    ("_osver", "MSVCRT__osver"),
    ("_pctype", "MSVCRT__pctype"),
    ("_pgmptr", "MSVCRT__pgmptr"),
    ("_pwctype", "MSVCRT__pwctype"),
    ("_rotl", "MSVCRT__rotl"),
    ("_rotr", "MSVCRT__rotr"),
    ("_stat", "_stat32"),
    ("_stati64", "_stat32i64"),
    ("_strcmpi", "_stricmp"),
    ("_sys_errlist", "MSVCRT__sys_errlist"),
    ("_sys_nerr", "MSVCRT__sys_nerr"),
    ("_timezone", "MSVCRT___timezone"),
    ("_tzname", "MSVCRT__tzname"),
    ("_utime", "_utime32"),
    ("_wcmdln", "MSVCRT__wcmdln"),
    ("_wctime", "_wctime32"),
    ("_wctype", "MSVCRT__wctype"),
    ("_wenviron", "MSVCRT__wenviron"),
    ("_winmajor", "MSVCRT__winmajor"),
    ("_winminor", "MSVCRT__winminor"),
    ("_winver", "MSVCRT__winver"),
    ("_wpgmptr", "MSVCRT__wpgmptr"),
    ("_wstat", "_wstat32"),
    ("_wstati64", "_wstat32i64"),
    ("_wutime", "_wutime32"),
    ("asin", "MSVCRT_asin"),
    ("atexit", "MSVCRT_atexit"),
    ("ctime", "_ctime32"),
    ("difftime", "_difftime32"),
    ("gmtime", "_gmtime32"),
    ("is_wctype", "iswctype"),
    ("localtime", "_localtime32"),
    ("mktime", "_mktime32"),
    ("putwc", "fputwc"),
    ("putwchar", "_fputwchar"),
    ("sqrt", "MSVCRT_sqrt"),
    ("swprintf", "_swprintf"),
    ("tanh", "MSVCRT_tanh"),
    ("time", "_time32"),
    ("vswprintf", "_vswprintf"),
];

/// Resolves an export with an explicit target in Wine's `msvcr71.spec`.
///
/// Export names are case-sensitive. Exports implemented under their own name, and unknown names,
/// return `None`.
#[must_use]
pub fn resolve_export_target(export: &str) -> Option<&'static str> {
    EXPORT_TARGETS
        .iter()
        .find_map(|&(name, target)| (name == export).then_some(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_makefile_and_spec_contract() {
        assert_eq!(MODULE, "msvcr71.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 834);
        assert_eq!(SPEC_STUB_DECLARATIONS, 26);
        assert_eq!(SOURCE_FILES, 39);
    }
}
