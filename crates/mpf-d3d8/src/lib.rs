//! Portable subsets of Wine `dlls/d3d8`.
//!
//! This crate includes build-contract metadata and a decoder for vertex declaration tokens.
mod vertex_token;

pub use vertex_token::{decode_token, token_len, DataType, VertexToken, VertexTokenError};

pub const MODULE: &str = "d3d8.dll";
pub const ARCHITECTURE: &str = "i386";
pub const IMPORTS: &str = "dxguid uuid wined3d";
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 10;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d8.dll");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(IMPORTS, "dxguid uuid wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (5, 0, 10)
        );
    }
}
