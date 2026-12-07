//! Seeds from Wine's `dlls/atl/tests/registrar.c` (`test_registrar`), run through a fake
//! registry that keeps keys by path. The `d`, `s` and `b` rows, the preserved/not-preserved
//! expectations and the unregister pass come from the Wine test.

use mpf_atl::{Error, Registrar, Registry, RootKey, Value};

const KEY: &str = r"HKCU\eebf73c4-50fd-478f-bbcf-db212221227a";

/// Keys are indices into `keys`; deleted keys stay in place, marked dead, so indices are stable.
struct Node {
    path: String,
    live: bool,
    values: Vec<(Option<String>, Value)>,
}

struct FakeRegistry {
    keys: Vec<Node>,
}

const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_FILE_NOT_FOUND: u32 = 2;

impl FakeRegistry {
    fn new() -> Self {
        Self {
            keys: vec![Node {
                path: "HKCU".to_owned(),
                live: true,
                values: Vec::new(),
            }],
        }
    }

    fn find(&self, path: &str) -> Option<usize> {
        self.keys.iter().position(|node| node.path == path)
    }

    fn child_path(&self, parent: Option<usize>, name: &[u16]) -> Result<String, u32> {
        let parent = parent.ok_or(ERROR_INVALID_HANDLE)?;
        Ok(format!(
            "{}\\{}",
            self.keys[parent].path,
            String::from_utf16_lossy(name)
        ))
    }

    fn value(&self, path: &str, name: &str) -> Option<&Value> {
        let node = self
            .keys
            .iter()
            .find(|node| node.live && node.path == path)?;
        node.values
            .iter()
            .find(|(value_name, _)| value_name.as_deref() == Some(name))
            .map(|(_, value)| value)
    }

    fn is_live(&self, path: &str) -> bool {
        self.keys.iter().any(|node| node.live && node.path == path)
    }
}

impl Registry for FakeRegistry {
    type Key = usize;

    fn root(&self, root: RootKey) -> usize {
        match root {
            RootKey::CurrentUser => 0,
            _ => panic!("the fake registry only models HKEY_CURRENT_USER"),
        }
    }

    fn create_key(&mut self, parent: Option<usize>, name: &[u16]) -> Result<usize, u32> {
        let path = self.child_path(parent, name)?;
        if let Some(index) = self.find(&path) {
            self.keys[index].live = true;
            return Ok(index);
        }
        self.keys.push(Node {
            path,
            live: true,
            values: Vec::new(),
        });
        Ok(self.keys.len() - 1)
    }

    fn open_key(&mut self, parent: Option<usize>, name: &[u16]) -> Result<usize, u32> {
        let path = self.child_path(parent, name)?;
        self.keys
            .iter()
            .position(|node| node.live && node.path == path)
            .ok_or(ERROR_FILE_NOT_FOUND)
    }

    fn close_key(&mut self, _key: usize) {}

    fn delete_key(&mut self, parent: Option<usize>, name: &[u16]) {
        // A missing parent handle names no key, so there is nothing to delete.
        if let Ok(path) = self.child_path(parent, name) {
            self.kill(|node_path| node_path == path);
        }
    }

    fn delete_tree(&mut self, parent: Option<usize>, name: &[u16]) {
        if let Ok(path) = self.child_path(parent, name) {
            let prefix = format!("{path}\\");
            self.kill(|node_path| node_path == path || node_path.starts_with(&prefix));
        }
    }

    fn set_value(
        &mut self,
        key: Option<usize>,
        name: Option<&[u16]>,
        value: &Value,
    ) -> Result<(), u32> {
        let key = key.ok_or(ERROR_INVALID_HANDLE)?;
        let name = name.map(String::from_utf16_lossy);
        let values = &mut self.keys[key].values;
        values.retain(|(existing, _)| *existing != name);
        values.push((name, value.clone()));
        Ok(())
    }
}

impl FakeRegistry {
    fn kill(&mut self, matches: impl Fn(&str) -> bool) {
        for node in &mut self.keys {
            if matches(&node.path) {
                node.live = false;
                node.values.clear();
            }
        }
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `HKCU`, the ForceRemove key from Wine's `textA` script, and every value of its block.
const WINE_SCRIPT: &str = r#"HKCU
{
    ForceRemove eebf73c4-50fd-478f-bbcf-db212221227a
    {
        val 'str1' = s 'string'
        val 'str2' = s 'str\"ing'
        val 'str3' = s 'str''ing'
        val 'dword_quoted_dec' = d '1'
        val 'dword_unquoted_dec' = d 1
        val 'dword_quoted_hex' = d '0xA'
        val 'dword_unquoted_hex' = d 0xA
        val 'dword_negative' = d -2147483648
        val 'dword_ulong' = d 2147483649
        val 'dword_max' = d 4294967295
        val 'dword_overrange' = d 4294967296
        val 'binary_quoted' = b 'deadbeef'
        val 'binary_unquoted' = b dead0123
    }
}"#;

/// The `(name, preserved, value)` rows of Wine's `dword_tests`. A preserved value is stored
/// exactly; otherwise the stored value must differ from the expected one.
const DWORD_CASES: [(&str, bool, i64); 8] = [
    ("dword_unquoted_dec", true, 1),
    ("dword_quoted_dec", true, 1),
    ("dword_quoted_hex", false, 0xA),
    ("dword_unquoted_hex", false, 0xA),
    ("dword_negative", false, -2_147_483_648),
    ("dword_ulong", true, 2_147_483_649),
    ("dword_max", true, 4_294_967_295),
    ("dword_overrange", false, 4_294_967_296),
];

#[test]
fn register_pass_writes_the_values_of_the_wine_test_script() {
    let mut reg = FakeRegistry::new();
    Registrar::default()
        .string_register(&mut reg, &utf16(WINE_SCRIPT), true)
        .expect("StringRegister should accept the Wine test script");

    assert_eq!(
        reg.value(KEY, "str1"),
        Some(&Value::Sz(utf16("string"))),
        "a plain quoted string should be stored as written"
    );
    assert_eq!(
        reg.value(KEY, "str2"),
        Some(&Value::Sz(utf16(r#"str\"ing"#))),
        "a backslash is not an escape in the script"
    );
    assert_eq!(
        reg.value(KEY, "str3"),
        Some(&Value::Sz(utf16("str'ing"))),
        "a doubled quote is one quote character"
    );
    for (name, preserved, expected) in DWORD_CASES {
        match reg.value(KEY, name) {
            Some(Value::Dword(actual)) if preserved => assert_eq!(
                i64::from(*actual),
                expected,
                "{name} should be stored as {expected}"
            ),
            Some(Value::Dword(actual)) => assert_ne!(
                i64::from(*actual),
                expected,
                "{name} should not be stored as {expected}"
            ),
            other => panic!("{name} should be a DWORD value, found {other:?}"),
        }
    }
    assert_eq!(
        reg.value(KEY, "binary_quoted"),
        Some(&Value::Binary(vec![0xde, 0xad, 0xbe, 0xef])),
        "a quoted hex string should decode to bytes"
    );
    assert_eq!(
        reg.value(KEY, "binary_unquoted"),
        Some(&Value::Binary(vec![0xde, 0xad, 0x01, 0x23])),
        "an unquoted hex word should decode to bytes"
    );
}

#[test]
fn unregister_pass_removes_the_force_removed_key() {
    let mut reg = FakeRegistry::new();
    let registrar = Registrar::default();
    registrar
        .string_register(&mut reg, &utf16(WINE_SCRIPT), true)
        .expect("register pass succeeds");
    assert!(reg.is_live(KEY), "the key should exist after registration");

    registrar
        .string_register(&mut reg, &utf16(WINE_SCRIPT), false)
        .expect("unregister pass succeeds");
    assert!(
        !reg.is_live(KEY),
        "ForceRemove should delete the key and its values on unregistration"
    );
    assert_eq!(reg.value(KEY, "str1"), None, "its values should be gone");
}

#[test]
fn failed_register_pass_runs_the_cleanup_and_reports_the_error() {
    let mut reg = FakeRegistry::new();
    let script =
        "HKCU { ForceRemove eebf73c4-50fd-478f-bbcf-db212221227a { val 'bad' = b 'abc' } }";
    let result = Registrar::default().string_register(&mut reg, &utf16(script), true);
    assert_eq!(
        result,
        Err(Error::Fail),
        "an odd-length binary value should fail the register pass"
    );
    assert!(
        !reg.is_live(KEY),
        "the unregister cleanup should remove the key the failed pass created"
    );
}

#[test]
fn replacements_expand_before_the_script_is_parsed() {
    let mut reg = FakeRegistry::new();
    let mut registrar = Registrar::default();
    registrar.add_replacement(&utf16("NAME"), &utf16("expanded"));
    registrar
        .string_register(
            &mut reg,
            &utf16("HKCU { ForceRemove eebf73c4-50fd-478f-bbcf-db212221227a { val 'v' = s '%NAME%' } }"),
            true,
        )
        .expect("register pass succeeds");
    assert_eq!(
        reg.value(KEY, "v"),
        Some(&Value::Sz(utf16("expanded"))),
        "%NAME% should expand to its replacement inside a quoted value"
    );
}

#[test]
fn unknown_root_is_an_exception() {
    let mut reg = FakeRegistry::new();
    let result = Registrar::default().string_register(&mut reg, &utf16("HKXX { }"), true);
    assert_eq!(
        result,
        Err(Error::Exception),
        "a root word that names no predefined key should be a malformed script"
    );
}
