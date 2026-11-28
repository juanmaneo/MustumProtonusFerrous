/// Win32 code page used when `DdeCreateStringHandle16` receives code page 0.
pub const CP_WINANSI: i16 = 1004;

/// Selects the source pointer passed by `DdeClientTransaction16`.
///
/// A byte count of `u32::MAX` denotes the execute-string form, where `pData` is an integer
/// value rather than a segmented pointer and must not be linearized with `MapSL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientTransactionData {
    MapSegmentedPointer(u32),
    PassThrough(u32),
}

/// Models the pointer selection performed before `DdeClientTransaction`.
pub fn client_transaction_data(pointer: u32, byte_count: u32) -> ClientTransactionData {
    if byte_count == u32::MAX {
        ClientTransactionData::PassThrough(pointer)
    } else {
        ClientTransactionData::MapSegmentedPointer(pointer)
    }
}

/// Applies the default code page in `DdeCreateStringHandle16`.
pub const fn create_string_handle_codepage(code_page: i16) -> i16 {
    if code_page == 0 {
        CP_WINANSI
    } else {
        code_page
    }
}

/// The `DdeAccessData16` result: a linear pointer must be mapped to a segmented pointer.
/// The source intentionally does not model `UnMapLS`; Wine's implementation notes a leak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessDataResult {
    pub linear_pointer: u32,
    pub map_to_segmented: bool,
}

pub const fn access_data_result(linear_pointer: u32) -> AccessDataResult {
    AccessDataResult {
        linear_pointer,
        map_to_segmented: true,
    }
}
