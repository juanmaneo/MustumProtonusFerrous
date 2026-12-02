//! Wine's pathname.c uses NUL-terminated reads even for its BSTR arguments.

use mpf_activeds::{
    Pathname, ADS_FORMAT_PROVIDER, ADS_FORMAT_SERVER, ADS_FORMAT_X500, ADS_FORMAT_X500_DN,
    ADS_SETTYPE_DN, ADS_SETTYPE_FULL, ADS_SETTYPE_PROVIDER, ADS_SETTYPE_SERVER, E_ADS_BAD_PATHNAME,
    S_OK,
};

#[test]
fn full_path_stops_at_the_first_nul() {
    let mut path = Pathname::default();
    for (input, output) in [
        ("LDAP:\0ignored", "LDAP://"),
        ("LDAP://server\0/ignored", "LDAP://server/"),
        (
            "LDAP://server/cn=User\0,dc=ignored",
            "LDAP://server/cn=User",
        ),
    ] {
        assert_eq!(path.set(input, ADS_SETTYPE_FULL), S_OK);
        assert_eq!(path.retrieve(ADS_FORMAT_X500).as_deref(), Ok(output));
    }
    let saved = path.clone();
    for input in ["LDAP://\0server", "LDAP://server/\0dn", "LD\0AP://server"] {
        assert_eq!(path.set(input, ADS_SETTYPE_FULL), E_ADS_BAD_PATHNAME);
        assert_eq!(path, saved);
    }
}

#[test]
fn component_setters_copy_only_the_nul_terminated_prefix() {
    let mut path = Pathname::default();
    for (kind, format, input, output) in [
        (
            ADS_SETTYPE_PROVIDER,
            ADS_FORMAT_PROVIDER,
            "WinNT\0ignored",
            "WinNT",
        ),
        (
            ADS_SETTYPE_SERVER,
            ADS_FORMAT_SERVER,
            "server\0ignored",
            "server",
        ),
        (
            ADS_SETTYPE_DN,
            ADS_FORMAT_X500_DN,
            "cn=User\0,dc=ignored",
            "cn=User",
        ),
    ] {
        assert_eq!(path.set(input, kind), S_OK);
        assert_eq!(path.retrieve(format).as_deref(), Ok(output));
    }
    assert_eq!(path.num_elements(), 1);
    assert_eq!(path.element(0).as_deref(), Ok("cn=User"));
}
