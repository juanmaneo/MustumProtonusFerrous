//! DOM type spellings from `domdoc.c::get_node_type_from_typestring`.

const TYPES: [&str; 12] = [
    "element",
    "attribute",
    "text",
    "cdatasection",
    "entityreference",
    "entity",
    "processinginstruction",
    "comment",
    "document",
    "documenttype",
    "documentfragment",
    "notation",
];

/// Case-insensitive type-name conversion, without VARIANT numeric coercion.
pub fn node_type_from_typestring(name: &str) -> Option<i32> {
    TYPES
        .iter()
        .position(|s| s.eq_ignore_ascii_case(name))
        .map(|i| i as i32 + 1)
}

/// Canonical type spelling, or `None` for NODE_INVALID and unknown values.
pub fn node_type_string(kind: i32) -> Option<&'static str> {
    usize::try_from(kind)
        .ok()
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| TYPES.get(i))
        .copied()
}

/// Fixed `nodeName` for nodes without a caller-supplied name.
/// Other types have instance-specific names and return `None` here.
pub fn fixed_node_name(kind: i32) -> Option<&'static str> {
    match kind {
        3 => Some("#text"),
        4 => Some("#cdata-section"),
        8 => Some("#comment"),
        9 => Some("#document"),
        11 => Some("#document-fragment"),
        _ => None,
    }
}
