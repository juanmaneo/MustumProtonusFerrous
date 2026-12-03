/// The ordinals of the `@ stub -noname` entries in `profapi.spec`, in spec order.
pub const EXPORTS: [u16; 17] = [
    101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,
];

/// Whether `dlls/profapi/profapi.spec` exports `name` by name.
/// Every entry is `-noname`, so no name resolves.
pub fn is_export(_name: &str) -> bool {
    false
}
