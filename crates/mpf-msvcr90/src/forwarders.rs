//! Export aliases and forwarders declared by Wine spec `dlls/msvcr90/msvcr90.spec`.

/// One explicit export-to-target mapping from the Wine spec.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExportTarget {
    pub export: &'static str,
    pub target: &'static str,
}

/// Explicit symbol aliases and data forwarders declared by the Wine spec.
pub const EXPORT_TARGETS: &[ExportTarget] = &[
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAA@ABV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAE@ABV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QEAA@AEBV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QEAA@PEBD@Z",
        target: "__non_rtti_object_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@AEAA@PEBQEBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAA@ABV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAE@ABV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QEAA@AEBV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAA@PBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAE@PBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QEAA@PEBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAA@ABV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAE@ABV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QEAA@AEBV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAA@PBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAE@PBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QEAA@PEBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABQBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABQBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBQEBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABQBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABQBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBQEBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UAA@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UAE@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UEAA@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UAA@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UAE@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UEAA@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UAA@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UAE@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UEAA@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UAA@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UAE@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UEAA@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UAA@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UAE@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UEAA@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??2@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??2@YAPEAX_K@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??2@YAPAXIHPBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??2@YAPEAX_KHPEBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??3@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??3@YAXPEAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QAAAAV01@ABV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QAEAAV01@ABV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QEAAAEAV01@AEBV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QAAAAV01@ABV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QAEAAV01@ABV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QEAAAEAV01@AEBV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QAAAAV01@ABV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QAEAAV01@ABV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QEAAAEAV01@AEBV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QAAAAV01@ABV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QAEAAV01@ABV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QEAAAEAV01@AEBV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??8type_info@@QBA_NABV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??8type_info@@QBE_NABV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??8type_info@@QEBA_NAEBV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??9type_info@@QBA_NABV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??9type_info@@QBE_NABV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??9type_info@@QEBA_NAEBV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??_7__non_rtti_object@std@@6B@",
        target: "__non_rtti_object_vtable",
    },
    ExportTarget {
        export: "??_7bad_cast@std@@6B@",
        target: "bad_cast_vtable",
    },
    ExportTarget {
        export: "??_7bad_typeid@std@@6B@",
        target: "bad_typeid_vtable",
    },
    ExportTarget {
        export: "??_7exception@@6B@",
        target: "exception_old_vtable",
    },
    ExportTarget {
        export: "??_7exception@std@@6B@",
        target: "exception_vtable",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QAAXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QAEXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QEAAXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QAAXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QAEXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QEAAXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_U@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??_U@YAPEAX_K@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??_U@YAPAXIHPBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??_U@YAPEAX_KHPEBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??_V@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??_V@YAXPEAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "?_invalid_parameter@@YAXPBG00II@Z",
        target: "_invalid_parameter",
    },
    ExportTarget {
        export: "?_invalid_parameter@@YAXPEBG00I_K@Z",
        target: "_invalid_parameter",
    },
    ExportTarget {
        export: "?_is_exception_typeof@@YAHABVtype_info@@PAU_EXCEPTION_POINTERS@@@Z",
        target: "_is_exception_typeof",
    },
    ExportTarget {
        export: "?_is_exception_typeof@@YAHAEBVtype_info@@PEAU_EXCEPTION_POINTERS@@@Z",
        target: "_is_exception_typeof",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QBAPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QBEPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QEBAPEBDPEAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_open@@YAHPBDHH@Z",
        target: "_open",
    },
    ExportTarget {
        export: "?_open@@YAHPEBDHH@Z",
        target: "_open",
    },
    ExportTarget {
        export: "?_query_new_handler@@YAP6AHI@ZXZ",
        target: "_query_new_handler",
    },
    ExportTarget {
        export: "?_query_new_handler@@YAP6AH_K@ZXZ",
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
        export: "?_set_new_handler@@YAP6AH_K@ZP6AH0@Z@Z",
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
        export: "?_set_se_translator@@YAP6AXIPEAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z",
        target: "_set_se_translator",
    },
    ExportTarget {
        export: "?_sopen@@YAHPBDHHH@Z",
        target: "_sopen",
    },
    ExportTarget {
        export: "?_sopen@@YAHPEBDHHH@Z",
        target: "_sopen",
    },
    ExportTarget {
        export: "?_wopen@@YAHPB_WHH@Z",
        target: "_wopen",
    },
    ExportTarget {
        export: "?_wopen@@YAHPEB_WHH@Z",
        target: "_wopen",
    },
    ExportTarget {
        export: "?_wsopen@@YAHPB_WHHH@Z",
        target: "_wsopen",
    },
    ExportTarget {
        export: "?_wsopen@@YAHPEB_WHHH@Z",
        target: "_wsopen",
    },
    ExportTarget {
        export: "?before@type_info@@QBAHABV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?before@type_info@@QBEHABV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?before@type_info@@QEBAHAEBV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?name@type_info@@QBAPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?name@type_info@@QBEPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?name@type_info@@QEBAPEBDPEAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QBAPBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QBEPBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QEBAPEBDXZ",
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
        export: "?swprintf@@YAHPAGIPBGZZ",
        target: "_snwprintf",
    },
    ExportTarget {
        export: "?swprintf@@YAHPA_WIPB_WZZ",
        target: "_snwprintf",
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
        export: "?vswprintf@@YAHPA_WIPB_WPAD@Z",
        target: "_vsnwprintf",
    },
    ExportTarget {
        export: "?what@exception@std@@UBAPBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "?what@exception@std@@UBEPBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "?what@exception@std@@UEBAPEBDXZ",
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
        export: "__CxxFrameHandler2",
        target: "__CxxFrameHandler",
    },
    ExportTarget {
        export: "__CxxFrameHandler3",
        target: "__CxxFrameHandler",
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
        export: "__create_locale",
        target: "_create_locale",
    },
    ExportTarget {
        export: "__daylight",
        target: "__p__daylight",
    },
    ExportTarget {
        export: "__dstbias",
        target: "__p__dstbias",
    },
    ExportTarget {
        export: "__free_locale",
        target: "_free_locale",
    },
    ExportTarget {
        export: "__get_current_locale",
        target: "_get_current_locale",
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
        export: "__timezone",
        target: "__p__timezone",
    },
    ExportTarget {
        export: "__tzname",
        target: "__p__tzname",
    },
    ExportTarget {
        export: "__unguarded_readlc_active",
        target: "MSVCRT___unguarded_readlc_active",
    },
    ExportTarget {
        export: "__vswprintf_l",
        target: "_vswprintf_l",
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
        export: "_calloc_crt",
        target: "calloc",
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
        export: "_copysignf",
        target: "copysignf",
    },
    ExportTarget {
        export: "__crt_debugger_hook",
        target: "_crt_debugger_hook",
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
        export: "_getc_nolock",
        target: "_fgetc_nolock",
    },
    ExportTarget {
        export: "_getdrives",
        target: "kernel32.GetLogicalDrives",
    },
    ExportTarget {
        export: "_getwc_nolock",
        target: "_fgetwc_nolock",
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
        export: "_logbf",
        target: "logbf",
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
        export: "_malloc_crt",
        target: "malloc",
    },
    ExportTarget {
        export: "_mbctype",
        target: "MSVCRT_mbctype",
    },
    ExportTarget {
        export: "_nextafter",
        target: "nextafter",
    },
    ExportTarget {
        export: "_nextafterf",
        target: "nextafterf",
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
        export: "_putc_nolock",
        target: "_fputc_nolock",
    },
    ExportTarget {
        export: "_putwc_nolock",
        target: "_fputwc_nolock",
    },
    ExportTarget {
        export: "_pwctype",
        target: "MSVCRT__pwctype",
    },
    ExportTarget {
        export: "_realloc_crt",
        target: "realloc",
    },
    ExportTarget {
        export: "_rotl",
        target: "MSVCRT__rotl",
    },
    ExportTarget {
        export: "_rotl64",
        target: "MSVCRT__rotl64",
    },
    ExportTarget {
        export: "_rotr",
        target: "MSVCRT__rotr",
    },
    ExportTarget {
        export: "_rotr64",
        target: "MSVCRT__rotr64",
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
        export: "_wcmdln",
        target: "MSVCRT__wcmdln",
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
        export: "_wpgmptr",
        target: "MSVCRT__wpgmptr",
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
        export: "is_wctype",
        target: "iswctype",
    },
    ExportTarget {
        export: "mbstowcs_s",
        target: "_mbstowcs_s",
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
        export: "setjmp",
        target: "_setjmp",
    },
    ExportTarget {
        export: "sqrt",
        target: "MSVCRT_sqrt",
    },
    ExportTarget {
        export: "sqrtf",
        target: "MSVCRT_sqrtf",
    },
    ExportTarget {
        export: "tanh",
        target: "MSVCRT_tanh",
    },
    ExportTarget {
        export: "tanhf",
        target: "MSVCRT_tanhf",
    },
];

/// Resolve an exported name to its explicit implementation or forwarded target.
pub fn resolve_export_target(export: &str) -> Option<&'static str> {
    EXPORT_TARGETS
        .iter()
        .find(|mapping| mapping.export == export)
        .map(|mapping| mapping.target)
}
