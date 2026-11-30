use mpf_comcat::matches_categories;

#[test]
fn requested_implemented_categories_must_all_exist_on_the_class() {
    assert!(matches_categories(
        &["{CAT-A}", "{CAT-B}"],
        &[],
        &["{CAT-A}"],
        &[],
    ));
    assert!(
        !matches_categories(&["{CAT-A}"], &[], &["{CAT-A}", "{CAT-B}"], &[]),
        "a missing requested implementation category should reject the class"
    );
}

#[test]
fn class_required_categories_must_all_be_requested() {
    assert!(matches_categories(
        &[],
        &["{CAT-A}", "{CAT-B}"],
        &[],
        &["{CAT-A}", "{CAT-B}", "{CAT-C}"],
    ));
    assert!(
        !matches_categories(&[], &["{CAT-A}"], &[], &[]),
        "an unrequested class requirement should reject the class"
    );
}

#[test]
fn categories_not_relevant_to_the_request_do_not_reject_the_class() {
    assert!(matches_categories(
        &["{CAT-A}", "{CAT-B}"],
        &["{CAT-C}"],
        &["{CAT-A}"],
        &["{CAT-C}", "{CAT-D}"],
    ));
}

#[test]
fn category_text_matching_is_ascii_case_insensitive() {
    assert!(matches_categories(
        &["{cat-a}"],
        &["{cat-b}"],
        &["{CAT-A}"],
        &["{CAT-B}"],
    ));
}

#[test]
fn empty_requested_implementation_list_skips_implementation_check() {
    assert!(matches_categories(&[], &[], &[], &[]));
    assert!(matches_categories(&["{CAT-A}"], &[], &[], &[]));
}
