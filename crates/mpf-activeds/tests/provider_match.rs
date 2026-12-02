use mpf_activeds::object_open::{find_provider, ProviderMatch};

#[test]
fn matches_provider_case_insensitively_before_colon() {
    let match_result = find_provider("lDaP://server/dn", ["LDAP", "WinNT"]);

    assert_eq!(
        match_result,
        Some(ProviderMatch {
            name: "LDAP".to_owned(),
            path_suffix: "//server/dn".to_owned(),
        }),
        "a registered provider should match regardless of path case"
    );
}

#[test]
fn provider_match_requires_colon_immediately_after_name() {
    assert_eq!(
        find_provider("LDAPx://server", ["LDAP"]),
        None,
        "a provider name that is only a path prefix should not match"
    );
    assert_eq!(
        find_provider("LDAP", ["LDAP"]),
        None,
        "a path without the provider delimiter should not match"
    );
}

#[test]
fn returns_first_registered_provider_when_names_overlap() {
    let selected = find_provider("ldap://server", ["LDAP", "L"]);

    assert_eq!(
        selected,
        Some(ProviderMatch {
            name: "LDAP".to_owned(),
            path_suffix: "//server".to_owned(),
        }),
        "Wine stops at the first matching provider in registry enumeration order"
    );
}

#[test]
fn no_registered_provider_matches_an_unrelated_path() {
    assert_eq!(
        find_provider("HTTP://server", ["LDAP", "WinNT"]),
        None,
        "an unrelated provider prefix should produce no match"
    );
}
