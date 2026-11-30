use crate::Guid;

/// Wine's module name passed to `__wine_spec_unimplemented_stub` for `stub` exports.
pub const MODULE_NAME: &str = "compobj.dll16";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// A `pascal` entry in `compobj.dll16.spec` with a C implementation in compobj.c.
    Pascal,
    /// A `cdecl` Win16 interface relay in the spec.
    Cdecl,
}

/// A spec export backed by a C body or relay in Wine 11.22.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    /// Name visible in the spec. For ordinal 14 this is `StringFromIID`, while the C alias is
    /// `StringFromCLSID16`.
    pub name: &'static str,
    pub kind: ExportKind,
    pub signature: &'static str,
    pub ret16: bool,
    /// C symbol after the spec alias, if the spec gives one.
    pub c_name: Option<&'static str>,
}

macro_rules! pascal {
    ($ordinal:literal, $name:literal, $signature:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Pascal,
            signature: $signature,
            ret16: false,
            c_name: None,
        }
    };
    ($ordinal:literal, $name:literal, ret16, $signature:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Pascal,
            signature: $signature,
            ret16: true,
            c_name: None,
        }
    };
    ($ordinal:literal, $name:literal, $signature:literal, $c_name:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Pascal,
            signature: $signature,
            ret16: false,
            c_name: Some($c_name),
        }
    };
    ($ordinal:literal, $name:literal, ret16, $signature:literal, $c_name:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Pascal,
            signature: $signature,
            ret16: true,
            c_name: Some($c_name),
        }
    };
}

macro_rules! cdecl {
    ($ordinal:literal, $name:literal, $signature:literal, $c_name:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Cdecl,
            signature: $signature,
            ret16: false,
            c_name: Some($c_name),
        }
    };
}

/// Function exports in the component that have C bodies; `@ stub` exports and data exports are
/// intentionally not mixed into this callable-body list.
pub const IMPLEMENTED_EXPORTS: &[Export] = &[
    pascal!(1, "CoBuildVersion", "", "CoBuildVersion16"),
    pascal!(2, "CoInitialize", "segptr", "CoInitialize16"),
    pascal!(3, "CoUninitialize", "", "CoUninitialize16"),
    pascal!(4, "CoGetMalloc", "long ptr", "CoGetMalloc16"),
    pascal!(
        5,
        "CoRegisterClassObject",
        "ptr ptr long long ptr",
        "CoRegisterClassObject16"
    ),
    pascal!(6, "CoRevokeClassObject", "long", "CoRevokeClassObject16"),
    pascal!(
        7,
        "CoGetClassObject",
        "segptr long ptr segptr segptr",
        "CoGetClassObject16"
    ),
    pascal!(
        13,
        "CoCreateInstance",
        "ptr ptr long ptr ptr",
        "CoCreateInstance16"
    ),
    pascal!(14, "StringFromIID", "ptr ptr", "StringFromCLSID16"),
    pascal!(15, "CoDisconnectObject", "ptr long", "CoDisconnectObject16"),
    pascal!(
        17,
        "CoFreeUnusedLibraries",
        ret16,
        "",
        "CoFreeUnusedLibraries16"
    ),
    pascal!(18, "IsEqualGUID", ret16, "ptr ptr", "IsEqualGUID16"),
    pascal!(19, "StringFromCLSID", "ptr ptr", "StringFromCLSID16"),
    pascal!(20, "CLSIDFromString", "str ptr", "CLSIDFromString16"),
    pascal!(23, "IsValidInterface", "segptr", "IsValidInterface16"),
    pascal!(
        27,
        "CoRegisterMessageFilter",
        "ptr ptr",
        "CoRegisterMessageFilter16"
    ),
    pascal!(
        30,
        "CoFileTimeToDosDateTime",
        ret16,
        "ptr ptr ptr",
        "CoFileTimeToDosDateTime16"
    ),
    pascal!(
        31,
        "CoDosDateTimeToFileTime",
        ret16,
        "word word ptr",
        "CoDosDateTimeToFileTime16"
    ),
    pascal!(34, "CoGetCurrentProcess", "", "CoGetCurrentProcess16"),
    pascal!(61, "CLSIDFromProgID", "str ptr", "CLSIDFromProgID16"),
    pascal!(62, "ProgIDFromCLSID", "ptr ptr", "ProgIDFromCLSID16"),
    pascal!(
        63,
        "CoLockObjectExternal",
        "segptr word word",
        "CoLockObjectExternal16"
    ),
    pascal!(
        71,
        "CoCreateStandardMalloc",
        "long ptr",
        "CoCreateStandardMalloc16"
    ),
    pascal!(73, "CoCreateGuid", "ptr", "CoCreateGuid16"),
    pascal!(
        76,
        "StringFromGUID2",
        ret16,
        "ptr ptr word",
        "StringFromGUID216"
    ),
    pascal!(82, "CoFileTimeNow", "ptr", "CoFileTimeNow16"),
    pascal!(94, "LookupETask", "ptr ptr", "LookupETask16"),
    pascal!(95, "SetETask", ret16, "word ptr", "SetETask16"),
    pascal!(115, "CoGetState", "ptr", "CoGetState16"),
    pascal!(
        116,
        "DllEntryPoint",
        "long word word word long word",
        "COMPOBJ_DllEntryPoint"
    ),
    pascal!(151, "CoMemAlloc", "long long long"),
    pascal!(201, "CALLOBJECTINWOW", "ptr ptr", "CallObjectInWOW"),
    cdecl!(
        500,
        "IMalloc16_QueryInterface",
        "ptr ptr ptr",
        "IMalloc16_fnQueryInterface"
    ),
    cdecl!(501, "IMalloc16_AddRef", "ptr", "IMalloc16_fnAddRef"),
    cdecl!(502, "IMalloc16_Release", "segptr", "IMalloc16_fnRelease"),
    cdecl!(503, "IMalloc16_Alloc", "ptr long", "IMalloc16_fnAlloc"),
    cdecl!(
        504,
        "IMalloc16_Realloc",
        "ptr segptr long",
        "IMalloc16_fnRealloc"
    ),
    cdecl!(505, "IMalloc16_Free", "ptr segptr", "IMalloc16_fnFree"),
    cdecl!(
        506,
        "IMalloc16_GetSize",
        "ptr segptr",
        "IMalloc16_fnGetSize"
    ),
    cdecl!(
        507,
        "IMalloc16_DidAlloc",
        "ptr segptr",
        "IMalloc16_fnDidAlloc"
    ),
    cdecl!(
        508,
        "IMalloc16_HeapMinimize",
        "ptr",
        "IMalloc16_fnHeapMinimize"
    ),
];

/// Find a C-backed function export by its spec-visible name (case-sensitive).
pub fn export(name: &str) -> Option<&'static Export> {
    IMPLEMENTED_EXPORTS.iter().find(|entry| entry.name == name)
}

/// Return the implementation convention for a C-backed function export.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export(name).map(|entry| entry.kind)
}

/// `_GUID_NULL` and the numbered legacy COM interfaces exported as data by this spec.
///
/// Wine's data initializers use GUIDs of the form `{ordinal-0000-0000-C000-000000000046}`.
pub fn legacy_guid(name: &str) -> Option<Guid> {
    let ordinal = match name {
        "_GUID_NULL" => return Some(Guid::NULL),
        "_IID_IUnknown" => 0,
        "_IID_IClassFactory" => 1,
        "_IID_IMalloc" => 2,
        "_IID_IMarshal" => 3,
        "_IID_IRpcChannel" => 4,
        "_IID_IRpcStub" => 5,
        "_IID_IStubManager" => 6,
        "_IID_IRpcProxy" => 7,
        "_IID_IProxyManager" => 8,
        "_IID_IPSFactory" => 9,
        "_IID_ILockBytes" => 10,
        "_IID_IStorage" => 11,
        "_IID_IStream" => 12,
        "_IID_IEnumSTATSTG" => 13,
        "_IID_IBindCtx" => 14,
        "_IID_IMoniker" => 15,
        "_IID_IRunningObjectTable" => 16,
        "_IID_IInternalMoniker" => 17,
        "_IID_IRootStorage" => 18,
        "_IID_IDfReserved1" => 19,
        "_IID_IDfReserved2" => 20,
        "_IID_IDfReserved3" => 21,
        "_IID_IMessageFilter" => 22,
        "_CLSID_StdMarshal" => 23,
        "_IID_IStdMarshalInfo" => 24,
        "_IID_IExternalConnection" => 25,
        _ => return None,
    };
    Some(Guid {
        data1: ordinal,
        data2: 0,
        data3: 0,
        data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
    })
}
