/// `EXCEPTION_WINE_STUB` from `winternl.h`: "stub entry point called".
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// All `@ stub` export names from `dxtrans.spec`, in spec order. The six DirectX
/// transforms are declared once per architecture (`-arch=arm`, `-arch=i386` and
/// the default win64 spelling), so each appears three times with the mangled
/// name of that architecture; `DllEnumClassObjects` is declared once.
pub const STUB_EXPORTS: [&str; 19] = [
    "?DXConstOverArray@@YAXPAVDXPMSAMPLE@@ABV1@K@Z",
    "?DXConstOverArray@@YGXPAVDXPMSAMPLE@@ABV1@K@Z",
    "?DXConstOverArray@@YAXPEAVDXPMSAMPLE@@AEBV1@K@Z",
    "?DXConstUnderArray@@YAXPAVDXPMSAMPLE@@ABV1@K@Z",
    "?DXConstUnderArray@@YGXPAVDXPMSAMPLE@@ABV1@K@Z",
    "?DXConstUnderArray@@YAXPEAVDXPMSAMPLE@@AEBV1@K@Z",
    "?DXDitherArray@@YAXPBUDXDITHERDESC@@@Z",
    "?DXDitherArray@@YGXPBUDXDITHERDESC@@@Z",
    "?DXDitherArray@@YAXPEBUDXDITHERDESC@@@Z",
    "?DXLinearInterpolateArray@@YAXPBVDXBASESAMPLE@@PAUDXLIMAPINFO@@PAV1@K@Z",
    "?DXLinearInterpolateArray@@YGXPBVDXBASESAMPLE@@PAUDXLIMAPINFO@@PAV1@K@Z",
    "?DXLinearInterpolateArray@@YAXPEBVDXBASESAMPLE@@PEAUDXLIMAPINFO@@PEAV1@K@Z",
    "?DXOverArray@@YAXPAVDXPMSAMPLE@@PBV1@K@Z",
    "?DXOverArray@@YGXPAVDXPMSAMPLE@@PBV1@K@Z",
    "?DXOverArray@@YAXPEAVDXPMSAMPLE@@PEBV1@K@Z",
    "?DXOverArrayMMX@@YAXPAVDXPMSAMPLE@@PBV1@K@Z",
    "?DXOverArrayMMX@@YGXPAVDXPMSAMPLE@@PBV1@K@Z",
    "?DXOverArrayMMX@@YAXPEAVDXPMSAMPLE@@PEBV1@K@Z",
    "DllEnumClassObjects",
];

/// The `RaiseException` call made by `__wine_spec_unimplemented_stub`.
/// The stub never returns: it loops on this call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`, modelled as
/// the exception it raises. Returns the exception the stub would raise (the
/// Rust model returns instead of looping forever).
pub fn unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        module,
        function,
    }
}
