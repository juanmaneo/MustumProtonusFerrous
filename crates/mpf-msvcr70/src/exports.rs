//! Explicit export remaps from Wine 11.22's `dlls/msvcr70/msvcr70.spec`.
//!
//! Exports without a trailing implementation token in the spec are not included: Wine resolves
//! those through their same-named definitions in the shared `msvcrt` implementation.

/// One `msvcr70.dll` export and the implementation symbol named by its spec entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportTarget {
    /// The name exposed by `msvcr70.dll`.
    pub export: &'static str,
    /// The implementation symbol, or a `module.symbol` forward target.
    pub target: &'static str,
}

/// Explicit export-to-implementation mappings from `msvcr70.spec`, in spec order.
pub static EXPORT_TARGETS: [ExportTarget; 136] = [
    ExportTarget {
        export: "??0__non_rtti_object@@QAE@ABV0@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@@QAE@PBD@Z",
        target: "__non_rtti_object_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@@AAE@PBQBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@@QAE@ABQBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@@QAE@ABV0@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@@QAE@PBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_typeid@@QAE@ABV0@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@@QAE@PBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0exception@@QAE@ABQBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@@QAE@ABV0@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@@QAE@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@@UAE@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@@UAE@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@@UAE@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1exception@@UAE@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UAE@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??2@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??3@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??4__non_rtti_object@@QAEAAV0@ABV0@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@@QAEAAV0@ABV0@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@@QAEAAV0@ABV0@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4exception@@QAEAAV0@ABV0@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??8type_info@@QBEHABV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??9type_info@@QBEHABV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??_7__non_rtti_object@@6B@",
        target: "__non_rtti_object_vtable",
    },
    ExportTarget {
        export: "??_7bad_cast@@6B@",
        target: "bad_cast_vtable",
    },
    ExportTarget {
        export: "??_7bad_typeid@@6B@",
        target: "bad_typeid_vtable",
    },
    ExportTarget {
        export: "??_7exception@@6B@",
        target: "exception_vtable",
    },
    ExportTarget {
        export: "??_E__non_rtti_object@@UAEPAXI@Z",
        target: "__non_rtti_object_vector_dtor",
    },
    ExportTarget {
        export: "??_Ebad_cast@@UAEPAXI@Z",
        target: "bad_cast_vector_dtor",
    },
    ExportTarget {
        export: "??_Ebad_typeid@@UAEPAXI@Z",
        target: "bad_typeid_vector_dtor",
    },
    ExportTarget {
        export: "??_Eexception@@UAEPAXI@Z",
        target: "exception_vector_dtor",
    },
    ExportTarget {
        export: "??_Fbad_cast@@QAEXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@@QAEXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_G__non_rtti_object@@UAEPAXI@Z",
        target: "__non_rtti_object_scalar_dtor",
    },
    ExportTarget {
        export: "??_Gbad_cast@@UAEPAXI@Z",
        target: "bad_cast_scalar_dtor",
    },
    ExportTarget {
        export: "??_Gbad_typeid@@UAEPAXI@Z",
        target: "bad_typeid_scalar_dtor",
    },
    ExportTarget {
        export: "??_Gexception@@UAEPAXI@Z",
        target: "exception_scalar_dtor",
    },
    ExportTarget {
        export: "??_U@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??_V@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "?_query_new_handler@@YAP6AHI@ZXZ",
        target: "_query_new_handler",
    },
    ExportTarget {
        export: "?_query_new_mode@@YAHXZ",
        target: "_query_new_mode",
    },
    ExportTarget {
        export: "?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z",
        target: "_set_new_handler",
    },
    ExportTarget {
        export: "?_set_new_mode@@YAHH@Z",
        target: "_set_new_mode",
    },
    ExportTarget {
        export: "?_set_se_translator@@YAP6AXIPAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z",
        target: "_set_se_translator",
    },
    ExportTarget {
        export: "?before@type_info@@QBEHABV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?name@type_info@@QBEPBDXZ",
        target: "type_info_name",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QBEPBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?set_new_handler@@YAP6AXXZP6AXXZ@Z",
        target: "set_new_handler",
    },
    ExportTarget {
        export: "?set_terminate@@YAP6AXXZP6AXXZ@Z",
        target: "set_terminate",
    },
    ExportTarget {
        export: "?set_unexpected@@YAP6AXXZP6AXXZ@Z",
        target: "set_unexpected",
    },
    ExportTarget {
        export: "?terminate@@YAXXZ",
        target: "terminate",
    },
    ExportTarget {
        export: "?unexpected@@YAXXZ",
        target: "unexpected",
    },
    ExportTarget {
        export: "?what@exception@@UBEPBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "$I10_OUTPUT",
        target: "I10_OUTPUT",
    },
    ExportTarget {
        export: "_HUGE",
        target: "MSVCRT__HUGE",
    },
    ExportTarget {
        export: "__argc",
        target: "MSVCRT___argc",
    },
    ExportTarget {
        export: "__argv",
        target: "MSVCRT___argv",
    },
    ExportTarget {
        export: "__badioinfo",
        target: "MSVCRT___badioinfo",
    },
    ExportTarget {
        export: "__initenv",
        target: "MSVCRT___initenv",
    },
    ExportTarget {
        export: "__lc_codepage",
        target: "MSVCRT___lc_codepage",
    },
    ExportTarget {
        export: "__lc_collate_cp",
        target: "MSVCRT___lc_collate_cp",
    },
    ExportTarget {
        export: "__lc_handle",
        target: "MSVCRT___lc_handle",
    },
    ExportTarget {
        export: "__mb_cur_max",
        target: "MSVCRT___mb_cur_max",
    },
    ExportTarget {
        export: "__p__iob",
        target: "__iob_func",
    },
    ExportTarget {
        export: "__pioinfo",
        target: "MSVCRT___pioinfo",
    },
    ExportTarget {
        export: "__setlc_active",
        target: "MSVCRT___setlc_active",
    },
    ExportTarget {
        export: "__threadhandle",
        target: "kernel32.GetCurrentThread",
    },
    ExportTarget {
        export: "__threadid",
        target: "kernel32.GetCurrentThreadId",
    },
    ExportTarget {
        export: "__unguarded_readlc_active",
        target: "MSVCRT___unguarded_readlc_active",
    },
    ExportTarget {
        export: "__wargv",
        target: "MSVCRT___wargv",
    },
    ExportTarget {
        export: "__winitenv",
        target: "MSVCRT___winitenv",
    },
    ExportTarget {
        export: "_abnormal_termination",
        target: "__intrinsic_abnormal_termination",
    },
    ExportTarget {
        export: "_acmdln",
        target: "MSVCRT__acmdln",
    },
    ExportTarget {
        export: "_adjust_fdiv",
        target: "MSVCRT__adjust_fdiv",
    },
    ExportTarget {
        export: "_commode",
        target: "MSVCRT__commode",
    },
    ExportTarget {
        export: "_copysign",
        target: "copysign",
    },
    ExportTarget {
        export: "_ctype",
        target: "MSVCRT__ctype",
    },
    ExportTarget {
        export: "_daylight",
        target: "MSVCRT___daylight",
    },
    ExportTarget {
        export: "_dstbias",
        target: "MSVCRT__dstbias",
    },
    ExportTarget {
        export: "_environ",
        target: "MSVCRT__environ",
    },
    ExportTarget {
        export: "_fmode",
        target: "MSVCRT__fmode",
    },
    ExportTarget {
        export: "_fstat",
        target: "_fstat32",
    },
    ExportTarget {
        export: "_fstati64",
        target: "_fstat32i64",
    },
    ExportTarget {
        export: "_ftime",
        target: "_ftime32",
    },
    ExportTarget {
        export: "_futime",
        target: "_futime32",
    },
    ExportTarget {
        export: "_getdrives",
        target: "kernel32.GetLogicalDrives",
    },
    ExportTarget {
        export: "_iob",
        target: "MSVCRT__iob",
    },
    ExportTarget {
        export: "_logb",
        target: "logb",
    },
    ExportTarget {
        export: "_longjmpex",
        target: "longjmp",
    },
    ExportTarget {
        export: "_lrotl",
        target: "MSVCRT__lrotl",
    },
    ExportTarget {
        export: "_lrotr",
        target: "MSVCRT__lrotr",
    },
    ExportTarget {
        export: "_mbctype",
        target: "MSVCRT_mbctype",
    },
    ExportTarget {
        export: "_mbsdup",
        target: "_strdup",
    },
    ExportTarget {
        export: "_nextafter",
        target: "nextafter",
    },
    ExportTarget {
        export: "_osplatform",
        target: "MSVCRT__osplatform",
    },
    ExportTarget {
        export: "_osver",
        target: "MSVCRT__osver",
    },
    ExportTarget {
        export: "_pctype",
        target: "MSVCRT__pctype",
    },
    ExportTarget {
        export: "_pgmptr",
        target: "MSVCRT__pgmptr",
    },
    ExportTarget {
        export: "_pwctype",
        target: "MSVCRT__pwctype",
    },
    ExportTarget {
        export: "_rotl",
        target: "MSVCRT__rotl",
    },
    ExportTarget {
        export: "_rotr",
        target: "MSVCRT__rotr",
    },
    ExportTarget {
        export: "_stat",
        target: "_stat32",
    },
    ExportTarget {
        export: "_stati64",
        target: "_stat32i64",
    },
    ExportTarget {
        export: "_strcmpi",
        target: "_stricmp",
    },
    ExportTarget {
        export: "_sys_errlist",
        target: "MSVCRT__sys_errlist",
    },
    ExportTarget {
        export: "_sys_nerr",
        target: "MSVCRT__sys_nerr",
    },
    ExportTarget {
        export: "_timezone",
        target: "MSVCRT___timezone",
    },
    ExportTarget {
        export: "_tzname",
        target: "MSVCRT__tzname",
    },
    ExportTarget {
        export: "_utime",
        target: "_utime32",
    },
    ExportTarget {
        export: "_wcmdln",
        target: "MSVCRT__wcmdln",
    },
    ExportTarget {
        export: "_wctime",
        target: "_wctime32",
    },
    ExportTarget {
        export: "_wctype",
        target: "MSVCRT__wctype",
    },
    ExportTarget {
        export: "_wenviron",
        target: "MSVCRT__wenviron",
    },
    ExportTarget {
        export: "_winmajor",
        target: "MSVCRT__winmajor",
    },
    ExportTarget {
        export: "_winminor",
        target: "MSVCRT__winminor",
    },
    ExportTarget {
        export: "_winver",
        target: "MSVCRT__winver",
    },
    ExportTarget {
        export: "_wpgmptr",
        target: "MSVCRT__wpgmptr",
    },
    ExportTarget {
        export: "_wstat",
        target: "_wstat32",
    },
    ExportTarget {
        export: "_wstati64",
        target: "_wstat32i64",
    },
    ExportTarget {
        export: "_wutime",
        target: "_wutime32",
    },
    ExportTarget {
        export: "asin",
        target: "MSVCRT_asin",
    },
    ExportTarget {
        export: "atexit",
        target: "MSVCRT_atexit",
    },
    ExportTarget {
        export: "ctime",
        target: "_ctime32",
    },
    ExportTarget {
        export: "difftime",
        target: "_difftime32",
    },
    ExportTarget {
        export: "gmtime",
        target: "_gmtime32",
    },
    ExportTarget {
        export: "is_wctype",
        target: "iswctype",
    },
    ExportTarget {
        export: "localtime",
        target: "_localtime32",
    },
    ExportTarget {
        export: "mktime",
        target: "_mktime32",
    },
    ExportTarget {
        export: "putwc",
        target: "fputwc",
    },
    ExportTarget {
        export: "putwchar",
        target: "_fputwchar",
    },
    ExportTarget {
        export: "sqrt",
        target: "MSVCRT_sqrt",
    },
    ExportTarget {
        export: "swprintf",
        target: "_swprintf",
    },
    ExportTarget {
        export: "tanh",
        target: "MSVCRT_tanh",
    },
    ExportTarget {
        export: "time",
        target: "_time32",
    },
    ExportTarget {
        export: "vswprintf",
        target: "_vswprintf",
    },
];

/// Resolve an export with an explicit implementation target in Wine's `msvcr70.spec`.
///
/// Returns `None` for unknown exports and for spec entries that use their own export name as the
/// implementation symbol.
pub fn resolve_export_target(export: &str) -> Option<&'static str> {
    EXPORT_TARGETS
        .iter()
        .find(|entry| entry.export == export)
        .map(|entry| entry.target)
}
