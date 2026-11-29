//! Port of the `@ stub` exports in `dlls/msmpeg2vdec/msmpeg2vdec.spec` (x86_64).

pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x0000_0001;

const MODULE: &str = "msmpeg2vdec.dll";

/// Record raised by `__wine_spec_unimplemented_stub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Builds the `__wine_spec_unimplemented_stub` exception record.
pub const fn wine_spec_unimplemented_stub(
    module: &'static str,
    function: &'static str,
) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        module,
        function,
    }
}

pub const fn get_h264_decoder_function_table() -> StubException {
    wine_spec_unimplemented_stub(MODULE, "GetH264DecoderFunctionTable")
}

pub const fn get_surface_cvideo_filter() -> StubException {
    wine_spec_unimplemented_stub(MODULE, "?GetSurface@CVIDEOfilter@@QEAAJHPEAEJ@Z")
}

pub const fn get_surface_size_cvideo_filter() -> StubException {
    wine_spec_unimplemented_stub(MODULE, "?GetSurfaceSize@CVIDEOfilter@@QEAAJHPEAJ@Z")
}

pub const fn load_surface_cvideo_filter() -> StubException {
    wine_spec_unimplemented_stub(MODULE, "?LoadSurface@CVIDEOfilter@@QEAAJHPEAEK@Z")
}
