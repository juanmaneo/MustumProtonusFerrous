//! Portable logic from Wine's `dlls/ddeml.dll16/ddeml.c` and
//! `dlls/ddeml.dll16/ddeml.dll16.spec`.
//!
//! This crate models the parts that do not require invoking Win16 or Win32 APIs:
//! conversation-context layout conversion, callback stack-word construction, thunk-slot
//! bookkeeping, and argument translations used by the exported wrappers. It does not provide
//! DDEML itself, execute callbacks, or map real segmented pointers.

mod callback;
mod exports;
mod mapping;
mod structures;
mod thunks;

pub use callback::{callback_words, split_words, CallbackArgs, CallbackWords};
pub use exports::{export, Export, EXPORTS};
pub use mapping::{
    access_data_result, client_transaction_data, create_string_handle_codepage, AccessDataResult,
    ClientTransactionData, CP_WINANSI,
};
pub use structures::{
    map_16_to_32, map_32_to_16, ConvContext16, ConvContext32, ConvInfo16, ConvInfo32,
};
pub use thunks::{Thunk, ThunkPool, MAX_THUNKS};

#[cfg(test)]
mod checks;
