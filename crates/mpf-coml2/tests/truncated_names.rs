use mpf_coml2::{prop_stg_name_to_fmt_id, Error};

#[test]
fn truncated_generic_names_are_rejected_without_reading_past_input() {
    for length in 0..27 {
        let name = vec![u16::from(b'A'); length];
        assert_eq!(
            prop_stg_name_to_fmt_id(Some(&name)),
            Err(Error::InvalidName),
            "generic name with {length} UTF-16 units should be rejected"
        );
    }
}

#[test]
fn nul_terminated_generic_name_must_have_all_encoded_units_before_nul() {
    let mut name = vec![u16::from(b'A'); 26];
    name.push(0);
    name.extend([u16::from(b'A'); 4]);

    assert_eq!(
        prop_stg_name_to_fmt_id(Some(&name)),
        Err(Error::InvalidName),
        "NUL before the final encoded unit should make a generic name invalid"
    );
}
