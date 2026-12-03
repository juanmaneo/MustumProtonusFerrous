use mpf_advpack::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

fn w(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn s(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn line(text: &str) -> InfLine {
    InfLine {
        text: w(text),
        first_field: w(text.split([',', '=']).next().unwrap_or_default()),
    }
}

#[derive(Default)]
struct FakeInf {
    custom: BTreeMap<String, String>,
    sections: BTreeMap<String, Vec<InfLine>>,
    destinations: BTreeMap<String, DestinationFields>,
    registry: Vec<(RegistryRoot, String, String, Vec<u16>)>,
    lookups: RefCell<Vec<(RegistryRoot, String, String)>>,
}

impl FakeInf {
    fn with_custom(mut self, install: &str, destination: &str) -> Self {
        self.custom
            .insert(install.to_string(), destination.to_string());
        self
    }

    fn with_section(mut self, name: &str, lines: Vec<InfLine>) -> Self {
        self.sections.insert(name.to_string(), lines);
        self
    }

    fn with_destination(
        mut self,
        name: &str,
        prefix: &str,
        key: &str,
        value: &str,
        fallback: &str,
    ) -> Self {
        self.destinations.insert(
            name.to_string(),
            DestinationFields {
                prefix: w(prefix),
                key: w(key),
                value: w(value),
                fallback: w(fallback),
            },
        );
        self
    }

    fn with_registry(mut self, root: RegistryRoot, key: &str, value: &str, data: Vec<u16>) -> Self {
        self.registry
            .push((root, key.to_string(), value.to_string(), data));
        self
    }
}

impl InfSource for FakeInf {
    fn custom_destination(&self, install_section: &[u16]) -> Option<Vec<u16>> {
        self.custom
            .get(&s(install_section))
            .map(|section| w(section))
    }

    fn section_lines(&self, section: &[u16]) -> Option<Vec<InfLine>> {
        self.sections.get(&s(section)).cloned()
    }

    fn destination_fields(&self, section: &[u16]) -> Option<DestinationFields> {
        self.destinations.get(&s(section)).cloned()
    }

    fn registry_value(&self, root: RegistryRoot, key: &[u16], value: &[u16]) -> Option<Vec<u16>> {
        let (key, value) = (s(key), s(value));
        self.lookups
            .borrow_mut()
            .push((root, key.clone(), value.clone()));
        self.registry
            .iter()
            .find(|(r, k, v, _)| *r == root && *k == key && *v == value)
            .map(|(_, _, _, data)| data.clone())
    }
}

fn base() -> FakeInf {
    FakeInf::default().with_custom("DefaultInstall", "CustomDest")
}

fn dest_fixture(inf: FakeInf) -> FakeInf {
    inf.with_destination("Dest", "HKLM", "Software\\Test", "Path", "C:\\Dest")
}

fn run(
    inf: &FakeInf,
    working_dir: Option<&str>,
) -> (Result<(), DestinationError>, Vec<(i32, String)>) {
    let working = working_dir.map(w);
    let mut calls = Vec::new();
    let result = set_ldids(
        inf,
        &w("DefaultInstall"),
        working.as_deref(),
        |ldid, dir| calls.push((ldid, s(dir))),
    );
    (result, calls)
}

fn call(ldid: i32, dir: &str) -> (i32, String) {
    (ldid, dir.to_string())
}

#[test]
fn no_custom_destination_is_a_noop() {
    let inf = FakeInf::default().with_section("CustomDest", vec![line("10=Dest")]);
    let inf = dest_fixture(inf);
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert!(calls.is_empty());
    assert!(inf.lookups.borrow().is_empty());
}

#[test]
fn custom_destination_naming_missing_section_is_a_noop() {
    let inf = dest_fixture(base());
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert!(calls.is_empty());
}

#[test]
fn lines_run_in_order_and_stop_at_a_missing_destination_section() {
    let inf = dest_fixture(base().with_section(
        "CustomDest",
        vec![line("10=Dest"), line("11=Missing"), line("12=Dest")],
    ));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::MissingSection(w("Missing"))));
    assert_eq!(calls, [call(10, "C:\\Dest")]);
}

#[test]
fn key_list_emits_each_ldid_with_the_resolved_directory() {
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10,11=Dest")]));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Dest"), call(11, "C:\\Dest")]);
}

#[test]
fn key_list_ends_at_first_empty_token() {
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10,,11=Dest")]));
    let (_, calls) = run(&inf, None);
    assert_eq!(calls, [call(10, "C:\\Dest")]);
}

#[test]
fn ldids_follow_wcstol_prefix_rules() {
    let inf =
        dest_fixture(base().with_section("CustomDest", vec![line("10, 11=Dest"), line("x=Dest")]));
    let (_, calls) = run(&inf, None);
    assert_eq!(
        calls,
        [
            call(10, "C:\\Dest"),
            call(11, "C:\\Dest"),
            call(0, "C:\\Dest")
        ]
    );
}

#[test]
fn line_without_equals_uses_first_field_as_key_and_text_as_value() {
    let inf = dest_fixture(base().with_section(
        "CustomDest",
        vec![InfLine {
            text: w("Dest"),
            first_field: w("13"),
        }],
    ));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(13, "C:\\Dest")]);
}

#[test]
fn value_skips_only_leading_spaces() {
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10=  \tDest")]));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::MissingSection(w("\tDest"))));
    assert!(calls.is_empty());
}

#[test]
fn value_is_cut_at_first_comma_and_flags_do_not_change_the_directory() {
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10=Dest,4,7")]));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Dest")]);
}

#[test]
fn empty_key_makes_no_directory_calls() {
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("=Dest")]));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert!(calls.is_empty());
}

#[test]
fn source_dir_value_uses_working_dir_case_insensitively() {
    let inf = dest_fixture(base().with_section(
        "CustomDest",
        vec![
            line("10=sOuRcEdIr"),
            line("11=   SourceDir"),
            line("12=Dest"),
        ],
    ));
    let (result, calls) = run(&inf, Some("C:\\Work"));
    assert_eq!(result, Ok(()));
    assert_eq!(
        calls,
        [
            call(10, "C:\\Work"),
            call(11, "C:\\Work"),
            call(12, "C:\\Dest")
        ]
    );
    assert_eq!(
        *inf.lookups.borrow(),
        [(
            RegistryRoot::LocalMachine,
            "Software\\Test".into(),
            "Path".into()
        )]
    );
}

#[test]
fn working_dir_is_cut_to_259_units() {
    let long = format!("C:\\{}", "a".repeat(300));
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10=SourceDir")]));
    let (_, calls) = run(&inf, Some(&long));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, long[..259]);
}

#[test]
fn source_dir_without_working_dir_is_a_section_name() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=SourceDir")])
        .with_destination("SourceDir", "HKLM", "k", "v", "C:\\Src");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Src")]);
}

#[test]
fn registry_data_replaces_fallback_and_is_not_unquoted() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "'HKCU'", "Software\\App", "'Path'", "C:\\Fallback")
        .with_registry(
            RegistryRoot::CurrentUser,
            "Software\\App",
            "Path",
            w("'C:\\Reg'"),
        );
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "'C:\\Reg'")]);
    assert_eq!(
        *inf.lookups.borrow(),
        [(
            RegistryRoot::CurrentUser,
            "Software\\App".into(),
            "Path".into()
        )]
    );
}

#[test]
fn registry_root_names_are_matched_exactly() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=Lower")])
        .with_destination("Lower", "hklm", "k", "v", "C:\\L")
        .with_registry(RegistryRoot::LocalMachine, "k", "v", w("C:\\Reg"));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\L")]);
    assert!(inf.lookups.borrow().is_empty());
}

#[test]
fn registry_root_field_longer_than_wine_buffer_is_oversized() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=Other")])
        .with_destination("Other", "HKEY_LOCAL_MACHINE", "k", "v", "C:\\O");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::OversizedField(w("Other"))));
    assert!(calls.is_empty());
}

#[test]
fn key_and_value_fields_must_fit_in_262_units() {
    let fits = "k".repeat(261);
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", &fits, "v", "C:\\Fallback");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Fallback")]);

    let too_long = "k".repeat(262);
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", &too_long, "v", "C:\\Fallback");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::OversizedField(w("Dest"))));
    assert!(calls.is_empty());

    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", &too_long, "C:\\Fallback");
    let (result, _) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::OversizedField(w("Dest"))));
}

#[test]
fn failed_registry_lookup_uses_quote_stripped_fallback() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", "v", "'C:\\Fallback'");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Fallback")]);
    assert_eq!(
        *inf.lookups.borrow(),
        [(RegistryRoot::LocalMachine, "k".into(), "v".into())]
    );
}

#[test]
fn registry_data_must_fit_in_max_path_units() {
    let mut fit = w(&format!("C:\\{}", "a".repeat(256)));
    fit.push(0);
    let inf = base()
        .with_section("CustomDest", vec![line("10=Fit"), line("11=Big")])
        .with_destination("Fit", "HKLM", "k1", "v", "C:\\Fallback")
        .with_destination("Big", "HKLM", "k2", "v", "C:\\Fallback")
        .with_registry(RegistryRoot::LocalMachine, "k1", "v", fit.clone())
        .with_registry(
            RegistryRoot::LocalMachine,
            "k2",
            "v",
            vec![u16::from(b'a'); 261],
        );
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, &s(&fit[..259])), call(11, "C:\\Fallback")]);
}

#[test]
fn registry_data_is_cut_at_its_first_nul() {
    let mut data = w("C:\\ab");
    data.extend([0, u16::from(b'x')]);
    let inf = dest_fixture(base().with_section("CustomDest", vec![line("10=Dest")])).with_registry(
        RegistryRoot::LocalMachine,
        "Software\\Test",
        "Path",
        data,
    );
    let (_, calls) = run(&inf, None);
    assert_eq!(calls, [call(10, "C:\\ab")]);
}

#[test]
fn fallback_must_fit_in_max_path_minus_terminator() {
    let fits = format!("C:\\{}", "b".repeat(256));
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", "v", &fits);
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, &fits)]);

    let long = format!("C:\\{}", "b".repeat(257));
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", "v", &long);
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Err(DestinationError::OversizedField(w("Dest"))));
    assert!(calls.is_empty());
}

#[test]
fn fallback_is_not_read_when_registry_data_is_used() {
    let long = format!("C:\\{}", "b".repeat(300));
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", "v", &long)
        .with_registry(RegistryRoot::LocalMachine, "k", "v", w("C:\\Reg"));
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "C:\\Reg")]);
}

#[test]
fn lone_quote_fallback_becomes_empty() {
    let inf = base()
        .with_section("CustomDest", vec![line("10=Dest")])
        .with_destination("Dest", "HKLM", "k", "v", "'");
    let (result, calls) = run(&inf, None);
    assert_eq!(result, Ok(()));
    assert_eq!(calls, [call(10, "")]);
}
