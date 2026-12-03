//! Export declarations from `dlls/amsi/amsi.spec`.

/// Module name that `__wine_spec_unimplemented_stub` receives from `@ stub` exports.
pub const AMSI_DLL_NAME: &str = "amsi.dll";

/// How `amsi.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// Has a body in `dlls/amsi/main.c`.
    Implemented,
    /// `@ stub`: calls `__wine_spec_unimplemented_stub`.
    Stub,
    /// `@ stdcall -private` with no body in `dlls/amsi/main.c`.
    PrivateWithoutBody,
}

/// The `@ stub` exports in `amsi.spec`, in declaration order.
pub(crate) const STUB_EXPORTS: [&str; 4] = [
    "AmsiUacInitialize",
    "AmsiUacScan",
    "AmsiUacUninitialize",
    "DllGetClassObject",
];

/// Returns how `amsi.spec` declares `name`, or `None` if it is not exported.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    match name {
        "AmsiCloseSession" | "AmsiInitialize" | "AmsiOpenSession" | "AmsiScanBuffer"
        | "AmsiScanString" | "AmsiUninitialize" => Some(ExportKind::Implemented),
        "DllCanUnloadNow" | "DllRegisterServer" | "DllUnregisterServer" => {
            Some(ExportKind::PrivateWithoutBody)
        }
        _ if STUB_EXPORTS.contains(&name) => Some(ExportKind::Stub),
        _ => None,
    }
}

/// Parameter type as written in an `amsi.spec` `stdcall` signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecType {
    Ptr,
    Wstr,
    Long,
}

/// Returns the parameter types declared by a `stdcall` export in `amsi.spec`.
///
/// Stub exports have no signature in the spec, so they return `None`.
pub fn stdcall_parameters(name: &str) -> Option<&'static [SpecType]> {
    use SpecType::{Long, Ptr, Wstr};
    match name {
        "AmsiCloseSession" | "AmsiOpenSession" => Some(&[Ptr, Ptr]),
        "AmsiInitialize" => Some(&[Wstr, Ptr]),
        "AmsiScanBuffer" => Some(&[Ptr, Ptr, Long, Wstr, Ptr, Ptr]),
        "AmsiScanString" => Some(&[Ptr, Wstr, Wstr, Ptr, Ptr]),
        "AmsiUninitialize" => Some(&[Ptr]),
        "DllCanUnloadNow" | "DllRegisterServer" | "DllUnregisterServer" => Some(&[]),
        _ => None,
    }
}

/// Returns the number of parameters declared by a `stdcall` export in `amsi.spec`.
pub fn stdcall_argument_count(name: &str) -> Option<usize> {
    stdcall_parameters(name).map(<[SpecType]>::len)
}

/// Returns the stack bytes that winebuild decorates a 32-bit `stdcall` export with.
///
/// Every `ptr`, `wstr` and `long` parameter occupies one 4-byte slot on i386.
pub fn stdcall_stack_bytes_i386(name: &str) -> Option<usize> {
    stdcall_parameters(name).map(|params| params.len() * 4)
}
