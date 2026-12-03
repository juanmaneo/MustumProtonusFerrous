use mpf_advpack::*;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[derive(Default)]
struct Store {
    calls: Vec<String>,
    writes: Vec<PerUserWrite>,
    fail_at: Option<usize>,
}
impl PerUserStore for Store {
    fn create_setup_key(&mut self) -> Result<(), AdvpackError> {
        self.calls.push(ACTIVE_SETUP_KEY.into());
        self.status()
    }
    fn create_component_key(&mut self, guid: &[u16]) -> Result<(), AdvpackError> {
        self.calls.push(String::from_utf16(guid).unwrap());
        self.status()
    }
    fn set_value(&mut self, write: &PerUserWrite) -> Result<(), AdvpackError> {
        self.writes.push(write.clone());
        Err(AdvpackError::Failed)
    }
}
impl Store {
    fn status(&self) -> Result<(), AdvpackError> {
        if self.fail_at == Some(self.calls.len()) {
            Err(AdvpackError::Failed)
        } else {
            Ok(())
        }
    }
}

#[test]
fn per_user_empty_input_does_not_open_registry() {
    let mut store = Store::default();
    assert_eq!(set_per_user_values(None, &mut store), Ok(()));
    assert_eq!(
        set_per_user_values(Some(&PerUserSection::default()), &mut store),
        Ok(())
    );
    assert!(store.calls.is_empty());
    assert!(store.writes.is_empty());
}

#[test]
fn per_user_writes_are_ordered_rollback_and_write_errors_are_ignored() {
    let section = PerUserSection {
        guid: w("guid"),
        display_name: w("Display"),
        locale: w("en"),
        stub: w("app.exe"),
        version: w("1,2,3,4"),
        component_id: w("comp"),
        is_installed: 7,
        rollback: true,
    };
    let mut store = Store::default();
    assert_eq!(set_per_user_values(Some(&section), &mut store), Ok(()));
    assert_eq!(store.calls, [ACTIVE_SETUP_KEY, "guid"]);
    assert_eq!(
        store.writes,
        vec![
            PerUserWrite {
                name: Some("StubPath"),
                value: RegistryValue::String(w("app.exe"))
            },
            PerUserWrite {
                name: Some("Version"),
                value: RegistryValue::String(w("1,2,3,4"))
            },
            PerUserWrite {
                name: Some("Locale"),
                value: RegistryValue::String(w("en"))
            },
            PerUserWrite {
                name: Some("ComponentID"),
                value: RegistryValue::String(w("comp"))
            },
            PerUserWrite {
                name: None,
                value: RegistryValue::String(w("Display"))
            },
            PerUserWrite {
                name: Some("IsInstalled"),
                value: RegistryValue::Dword(7)
            },
        ]
    );
    for fail_at in [1, 2] {
        let mut store = Store {
            fail_at: Some(fail_at),
            ..Store::default()
        };
        assert_eq!(
            set_per_user_values(Some(&section), &mut store),
            Err(AdvpackError::Failed)
        );
        assert_eq!(store.calls.len(), fail_at);
        assert!(store.writes.is_empty());
    }
}

#[test]
fn empty_strings_are_not_written_but_is_installed_always_is() {
    let section = PerUserSection {
        guid: w("guid\0ignored"),
        stub: w("\0ignored"),
        ..PerUserSection::default()
    };
    let mut store = Store::default();
    set_per_user_values(Some(&section), &mut store).unwrap();
    assert_eq!(store.calls[1], "guid");
    assert_eq!(
        store.writes,
        vec![PerUserWrite {
            name: Some("IsInstalled"),
            value: RegistryValue::Dword(0)
        }]
    );
}

#[test]
fn user_stub_lookup_preserves_query_failure_and_buffer_rules() {
    assert_eq!(
        user_stub_command(None, false, false, None),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        user_stub_command(Some(&[]), true, true, None),
        Err(AdvpackError::InvalidArgument)
    );
    for (setup, component) in [(false, true), (true, false)] {
        assert_eq!(
            user_stub_command(Some(&w("guid")), setup, component, None),
            Err(AdvpackError::Failed)
        );
    }
    for value in [None, Some(w("")), Some(w(&"x".repeat(260)))] {
        assert_eq!(
            user_stub_command(Some(&w("guid")), true, true, value.as_deref()),
            Ok(None)
        );
    }
    for text in ["%SystemRoot%\\app.exe".to_owned(), "x".repeat(259)] {
        assert_eq!(
            user_stub_command(Some(&w("guid")), true, true, Some(&w(&text))),
            Ok(Some(w(&text)))
        );
    }
}

#[test]
fn user_stub_length_check_counts_an_embedded_terminator() {
    assert_eq!(
        user_stub_command(Some(&w("guid")), true, true, Some(&w("abc\0def"))),
        Ok(Some(w("abc")))
    );
    let full = format!("{}\0", "x".repeat(259));
    assert_eq!(
        user_stub_command(Some(&w("guid")), true, true, Some(&w(&full))),
        Ok(Some(w(&"x".repeat(259))))
    );
    let too_long = format!("{}\0", "x".repeat(260));
    assert_eq!(
        user_stub_command(Some(&w("guid")), true, true, Some(&w(&too_long))),
        Ok(None)
    );
}
