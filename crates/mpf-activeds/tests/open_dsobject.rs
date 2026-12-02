//! `ADsOpenObject` and `ADsGetObject` from `dlls/activeds/activeds_main.c`, run against a fake
//! provider registry and COM activation.

use std::collections::VecDeque;

use mpf_activeds::guid::{Guid, IID_IADS_DN_WITH_BINARY, IID_IADS_PATHNAME};
use mpf_activeds::object_open::ADS_SECURE_AUTHENTICATION;
use mpf_activeds::open_dsobject::{
    ads_get_object, ads_open_object, OpenError, OpenRequest, ProviderBackend,
};
use mpf_activeds::{HResult, E_ADS_BAD_PATHNAME, E_FAIL, E_NOINTERFACE};

/// One `OpenDSObject` call, as the fake backend saw it.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    progid: String,
    path: String,
    user: Option<String>,
    password: Option<String>,
    flags: u32,
}

/// The outcome scripted for one `CoCreateInstance` and `OpenDSObject` attempt. `None` models a
/// ProgID or class that cannot be resolved or created.
type Script = Option<Result<&'static str, HResult>>;

struct Fake {
    /// `None` models a missing `Software\Microsoft\ADs\Providers` key.
    providers: Option<Vec<&'static str>>,
    /// Each provider's default value, which names its ProgID. `None` is a missing value.
    progids: Vec<(&'static str, Option<&'static str>)>,
    script: VecDeque<Script>,
    /// The only interface that `QueryInterface` on the dispatch succeeds for.
    supported_iid: Guid,
    seen: Vec<Seen>,
}

impl ProviderBackend for Fake {
    type Dispatch = &'static str;
    type Object = &'static str;

    fn provider_names(&self) -> Option<Vec<String>> {
        self.providers
            .as_ref()
            .map(|names| names.iter().map(|name| (*name).to_owned()).collect())
    }

    fn provider_progid(&self, provider: &str) -> Option<String> {
        self.progids
            .iter()
            .find(|(name, _)| *name == provider)
            .and_then(|(_, progid)| progid.map(str::to_owned))
    }

    fn open_ds_object(
        &mut self,
        progid: &str,
        request: &OpenRequest<'_>,
    ) -> Option<Result<Self::Dispatch, HResult>> {
        self.seen.push(Seen {
            progid: progid.to_owned(),
            path: request.path.to_owned(),
            user: request.user.map(str::to_owned),
            password: request.password.map(str::to_owned),
            flags: request.flags,
        });
        self.script.pop_front().flatten()
    }

    fn query_interface(
        &self,
        dispatch: Self::Dispatch,
        iid: &Guid,
    ) -> Result<Self::Object, HResult> {
        if *iid == self.supported_iid {
            Ok(dispatch)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

fn ldap_backend(script: Vec<Script>) -> Fake {
    Fake {
        providers: Some(vec!["WinNT", "LDAP"]),
        progids: vec![
            ("WinNT", Some("WinNT.Provider")),
            ("LDAP", Some("LDAP.Provider")),
        ],
        script: script.into(),
        supported_iid: IID_IADS_PATHNAME,
        seen: Vec::new(),
    }
}

fn request(path: &str, flags: u32) -> OpenRequest<'_> {
    OpenRequest {
        path,
        user: None,
        password: None,
        flags,
        iid: IID_IADS_PATHNAME,
    }
}

#[test]
fn missing_providers_key_is_e_fail() {
    let mut backend = Fake {
        providers: None,
        ..ldap_backend(vec![])
    };

    assert_eq!(
        ads_open_object(&mut backend, &request("LDAP://x", 0)),
        Err(OpenError::Failed)
    );
    assert!(backend.seen.is_empty());
}

#[test]
fn path_with_no_registered_provider_is_e_fail_and_activates_nothing() {
    let mut backend = ldap_backend(vec![Some(Ok("object"))]);

    assert_eq!(
        ads_open_object(&mut backend, &request("HTTP://x", 0)),
        Err(OpenError::Failed)
    );
    assert!(backend.seen.is_empty());
}

#[test]
fn matching_provider_opens_the_full_path_with_the_request_fields() {
    let mut backend = ldap_backend(vec![Some(Ok("object"))]);
    let req = OpenRequest {
        path: "ldap://server/dn",
        user: Some("alice"),
        password: Some("secret"),
        flags: 3,
        iid: IID_IADS_PATHNAME,
    };

    assert_eq!(ads_open_object(&mut backend, &req), Ok("object"));
    assert_eq!(
        backend.seen,
        [Seen {
            progid: "LDAP.Provider".to_owned(),
            path: "ldap://server/dn".to_owned(),
            user: Some("alice".to_owned()),
            password: Some("secret".to_owned()),
            flags: 3,
        }]
    );
}

#[test]
fn provider_without_a_progid_value_is_e_fail() {
    let mut backend = Fake {
        providers: Some(vec!["LDAP"]),
        progids: vec![("LDAP", None)],
        ..ldap_backend(vec![Some(Ok("object"))])
    };

    assert_eq!(
        ads_open_object(&mut backend, &request("LDAP://x", 0)),
        Err(OpenError::Failed)
    );
    assert!(backend.seen.is_empty());
}

#[test]
fn class_creation_failure_is_e_fail() {
    let mut backend = ldap_backend(vec![None]);

    assert_eq!(
        ads_open_object(&mut backend, &request("LDAP://x", 0)),
        Err(OpenError::Failed)
    );
    assert_eq!(backend.seen.len(), 1);
}

#[test]
fn open_ds_object_failure_hresult_is_returned_unchanged() {
    let mut backend = ldap_backend(vec![Some(Err(E_ADS_BAD_PATHNAME))]);

    assert_eq!(
        ads_open_object(&mut backend, &request("LDAP://x", 0)),
        Err(OpenError::Provider(E_ADS_BAD_PATHNAME))
    );
}

#[test]
fn query_interface_failure_is_returned_for_the_requested_iid() {
    let mut backend = ldap_backend(vec![Some(Ok("dispatch"))]);
    let req = OpenRequest {
        iid: IID_IADS_DN_WITH_BINARY,
        ..request("LDAP://x", 0)
    };

    assert_eq!(
        ads_open_object(&mut backend, &req),
        Err(OpenError::Provider(E_NOINTERFACE))
    );
}

#[test]
fn only_the_first_matching_provider_is_tried() {
    let mut backend = Fake {
        providers: Some(vec!["LDAP", "ldap"]),
        progids: vec![("LDAP", Some("First")), ("ldap", Some("Second"))],
        ..ldap_backend(vec![None, Some(Ok("object"))])
    };

    assert_eq!(
        ads_open_object(&mut backend, &request("LDAP://x", 0)),
        Err(OpenError::Failed)
    );
    assert_eq!(backend.seen.len(), 1);
    assert_eq!(backend.seen[0].progid, "First");
}

#[test]
fn get_object_uses_secure_authentication_without_credentials() {
    let mut backend = ldap_backend(vec![Some(Ok("object"))]);

    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Ok("object")
    );
    assert_eq!(
        backend.seen,
        [Seen {
            progid: "LDAP.Provider".to_owned(),
            path: "LDAP://x".to_owned(),
            user: None,
            password: None,
            flags: ADS_SECURE_AUTHENTICATION,
        }]
    );
}

#[test]
fn get_object_retries_with_no_flags_after_an_ordinary_failure() {
    let mut backend = ldap_backend(vec![Some(Err(0x8007_0005)), Some(Ok("object"))]);

    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Ok("object")
    );
    let flags: Vec<u32> = backend.seen.iter().map(|seen| seen.flags).collect();
    assert_eq!(flags, [ADS_SECURE_AUTHENTICATION, 0]);
}

#[test]
fn get_object_retries_after_e_fail_from_the_provider_lookup() {
    let mut backend = ldap_backend(vec![None, Some(Ok("object"))]);

    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Ok("object")
    );
    let flags: Vec<u32> = backend.seen.iter().map(|seen| seen.flags).collect();
    assert_eq!(flags, [ADS_SECURE_AUTHENTICATION, 0]);
}

#[test]
fn get_object_reports_the_retry_error_when_both_attempts_fail() {
    let mut backend = ldap_backend(vec![Some(Err(0x8007_0005)), Some(Err(0x8007_0006))]);

    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Err(OpenError::Provider(0x8007_0006))
    );
    assert_eq!(backend.seen.len(), 2);
}

#[test]
fn get_object_does_not_retry_on_bad_pathname() {
    let mut backend = ldap_backend(vec![Some(Err(E_ADS_BAD_PATHNAME)), Some(Ok("object"))]);

    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Err(OpenError::Provider(E_ADS_BAD_PATHNAME))
    );
    assert_eq!(backend.seen.len(), 1);
}

#[test]
fn open_errors_preserve_hresult_values() {
    assert_eq!(OpenError::Failed.hresult(), E_FAIL);
    assert_eq!(
        OpenError::Provider(E_ADS_BAD_PATHNAME).hresult(),
        E_ADS_BAD_PATHNAME
    );
}

#[test]
fn opening_copies_nul_terminated_strings_to_the_provider() {
    let mut backend = ldap_backend(vec![Some(Ok("object"))]);
    let req = OpenRequest {
        path: "LDAP://server\0ignored",
        user: Some("alice\0ignored"),
        password: Some("\0ignored"),
        ..request("unused", 5)
    };
    assert_eq!(ads_open_object(&mut backend, &req), Ok("object"));
    assert_eq!(backend.seen[0].path, "LDAP://server");
    assert_eq!(backend.seen[0].user.as_deref(), Some("alice"));
    assert_eq!(backend.seen[0].password.as_deref(), Some(""));
}

#[test]
fn non_s_ok_status_is_passed_through_and_retried_by_get_object() {
    // Wine checks hr == S_OK, not SUCCEEDED(hr). The backend puts any other status in Err.
    let mut backend = ldap_backend(vec![Some(Err(1)), Some(Ok("object"))]);
    assert_eq!(
        ads_get_object(&mut backend, "LDAP://x", IID_IADS_PATHNAME),
        Ok("object")
    );
    assert_eq!(backend.seen.len(), 2);
}
