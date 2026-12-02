use mpf_xmllite::{surrogate_entity, WC_E_XMLCHARACTER};

#[test]
fn surrogate_entity_uses_wine_low_then_high_argument_order() {
    let entity = surrogate_entity(0xde00, 0xd83d);
    assert_eq!(
        entity,
        Ok("&#x1F600;".encode_utf16().collect()),
        "low surrogate followed by high surrogate should encode the pair"
    );
}

#[test]
fn surrogate_entity_rejects_non_pair_arguments() {
    for (low, high) in [(0xd83d, 0xde00), (0x0041, 0xd83d), (0xde00, 0x0041)] {
        assert_eq!(
            surrogate_entity(low, high),
            Err(WC_E_XMLCHARACTER),
            "arguments that are not low-then-high surrogates should be rejected"
        );
    }
}
