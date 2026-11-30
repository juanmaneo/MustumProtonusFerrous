//! Portable form of `ADsEncodeBinaryData`: each byte becomes a backslash and two uppercase hex
//! digits, the escaped-octet form used for LDAP binary values.
//!
//! The reference is a stub, so this follows the documented ActiveDS contract. Allocation of the
//! output buffer is not modeled.

/// Encodes `data` as `\XX` escaped octets, with an empty string for empty input.
pub fn encode_binary_data(data: &[u8]) -> String {
    data.iter().map(|byte| format!("\\{byte:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::encode_binary_data;

    #[test]
    fn empty_input_encodes_to_empty_string() {
        assert_eq!(encode_binary_data(&[]), "");
    }

    #[test]
    fn each_byte_becomes_an_escaped_uppercase_octet() {
        assert_eq!(encode_binary_data(&[0x00]), "\\00");
        assert_eq!(encode_binary_data(&[0x0A, 0xAB, 0xFF]), "\\0A\\AB\\FF");
        assert_eq!(encode_binary_data(b"Hi"), "\\48\\69");
    }
}
