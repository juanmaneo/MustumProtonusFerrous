use mpf_profapi::{stub_for_ordinal, wine_spec_unimplemented_stub, UnknownOrdinal, EXPORTS};

#[test]
fn every_spec_ordinal_resolves_to_its_stub_exception() {
    for name in EXPORTS {
        let ordinal = name.parse::<u16>().expect("spec ordinal should be numeric");
        assert_eq!(
            stub_for_ordinal(ordinal).expect("spec ordinal should resolve"),
            wine_spec_unimplemented_stub("profapi.dll", name),
            "ordinal {ordinal} should carry its decimal identifier"
        );
    }
}

#[test]
fn error_message_names_the_ordinal() {
    assert_eq!(
        UnknownOrdinal(118).to_string(),
        "profapi.dll does not export ordinal 118"
    );
}

#[test]
fn unexported_ordinals_return_a_typed_error() {
    for ordinal in [0, 100, 118, u16::MAX] {
        assert_eq!(
            stub_for_ordinal(ordinal),
            Err(UnknownOrdinal(ordinal)),
            "ordinal {ordinal} should not resolve"
        );
    }
}
