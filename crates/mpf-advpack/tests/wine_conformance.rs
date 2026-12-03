//! Cases seeded from Wine's `dlls/advpack/tests`. Each test names the Wine test it mirrors.

use mpf_advpack::*;

fn w(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[derive(Default)]
struct CountingStore {
    calls: usize,
}

impl PerUserStore for CountingStore {
    fn create_setup_key(&mut self) -> Result<(), AdvpackError> {
        self.calls += 1;
        Ok(())
    }

    fn create_component_key(&mut self, _guid: &[u16]) -> Result<(), AdvpackError> {
        self.calls += 1;
        Ok(())
    }

    fn set_value(&mut self, _write: &PerUserWrite) -> Result<(), AdvpackError> {
        self.calls += 1;
        Ok(())
    }
}

fn cabinet_nodes() -> Vec<CabinetFile> {
    ["a.txt", "b.txt", "testdir\\c.txt", "testdir\\d.txt"]
        .into_iter()
        .map(|name| CabinetFile {
            name: name.as_bytes().to_vec(),
            extract: true,
        })
        .collect()
}

fn extract_flags(nodes: &[CabinetFile]) -> Vec<bool> {
    nodes.iter().map(|node| node.extract).collect()
}

// setperusersecvalues_test: szGUID[0] == '\0' with the other fields populated succeeds and
// creates no key.
#[test]
fn per_user_empty_guid_with_other_fields_set_writes_nothing() {
    let section = PerUserSection {
        guid: w("\0{GUID}"),
        display_name: w("Display"),
        locale: w("en"),
        stub: w("app.exe"),
        version: w("1,0,0,0"),
        component_id: w("comp"),
        is_installed: 1,
        rollback: true,
    };
    let mut store = CountingStore::default();
    assert_eq!(set_per_user_values(Some(&section), &mut store), Ok(()));
    assert_eq!(store.calls, 0);
}

// translateinfstring_test: the first call passes NULL for every argument.
#[test]
fn translate_inf_string_rejects_null_inf_section_key_or_required_size() {
    assert_eq!(
        check_translate_inf_string(None, None, None, false),
        Err(AdvpackError::InvalidArgument)
    );

    let inf = w(r"c:\a.inf");
    let section = w("Options.NTx86");
    let cases = [
        (
            None,
            Some(section.as_slice()),
            Some(section.as_slice()),
            true,
        ),
        (Some(inf.as_slice()), None, Some(section.as_slice()), true),
        (Some(inf.as_slice()), Some(section.as_slice()), None, true),
        (
            Some(inf.as_slice()),
            Some(section.as_slice()),
            Some(section.as_slice()),
            false,
        ),
    ];
    for (inf_filename, translate_section, translate_key, required_size) in cases {
        assert_eq!(
            check_translate_inf_string(
                inf_filename,
                translate_section,
                translate_key,
                required_size
            ),
            Err(AdvpackError::InvalidArgument)
        );
    }
    assert_eq!(
        check_translate_inf_string(
            Some(inf.as_slice()),
            Some(section.as_slice()),
            Some(section.as_slice()),
            true
        ),
        Ok(())
    );
}

// translateinfstring_test: TranslateInfStringW only checks pointers; an empty string is valid.
#[test]
fn translate_inf_string_empty_strings_pass_the_pointer_check() {
    assert_eq!(
        check_translate_inf_string(Some(&[]), Some(&[]), Some(&[]), true),
        Ok(())
    );
}

// translateinfstringex_test: NULL hinf, NULL filename, NULL translate section and NULL key are
// E_INVALIDARG; empty filename and section strings are not rejected by the check.
#[test]
fn translate_inf_string_ex_rejects_null_handle_or_pointers() {
    let inf = w(r"c:\a.inf");
    let section = w("Options.NTx86");
    let key = w("InstallDir");

    assert_eq!(
        check_translate_inf_string_ex(
            false,
            Some(inf.as_slice()),
            Some(section.as_slice()),
            Some(key.as_slice())
        ),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_translate_inf_string_ex(true, None, Some(section.as_slice()), Some(key.as_slice())),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_translate_inf_string_ex(true, Some(inf.as_slice()), None, Some(key.as_slice())),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_translate_inf_string_ex(true, Some(inf.as_slice()), Some(section.as_slice()), None),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_translate_inf_string_ex(true, Some(&[]), Some(&[]), Some(&[])),
        Ok(())
    );
}

// test_ExtractFiles: NULL cabinet or destination is E_INVALIDARG before any file access.
#[test]
fn extract_files_rejects_null_cabinet_or_destination() {
    assert_eq!(
        check_extract_files_args(None, Some(b"dest")),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_extract_files_args(Some(b"extract.cab"), None),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_extract_files_args(Some(b"extract.cab"), Some(b"dest")),
        Ok(())
    );
}

// test_ExtractFiles: a padded list (spaces, tabs and colons around the names) selects the
// matching nodes.
#[test]
fn extract_files_padded_file_list_selects_named_nodes() {
    let mut nodes = cabinet_nodes();
    assert_eq!(
        select_cabinet_files(Some(b" :\t: a.txt:testdir\\c.txt  \t:"), &mut nodes),
        Ok(())
    );
    assert_eq!(extract_flags(&nodes), [true, false, true, false]);
}

// test_ExtractFiles: lists with a leading non-trimmed name, an empty list, or an unknown name
// fail the count check.
#[test]
fn extract_files_bad_file_lists_fail() {
    let lists: [&[u8]; 3] = [
        b" +-\\ a.txt:testdir\\c.txt  a_:",
        b"",
        b"a.txt:idontexist:testdir\\c.txt",
    ];
    for list in lists {
        assert_eq!(
            select_cabinet_files(Some(list), &mut cabinet_nodes()),
            Err(AdvpackError::Failed)
        );
    }
}

// test_RunSetupCommand: NULL command, and a NULL directory, are E_INVALIDARG.
#[test]
fn run_setup_command_rejects_null_command_or_directory() {
    let env = InstallEnvironment {
        current_dir: w(r"C:\cwd"),
        windows_dir: w(r"C:\Windows"),
        inf_in_current_dir: false,
    };
    assert_eq!(
        plan_run_setup(None, Some(&w("Install")), Some(&w("Dir")), 0, &env),
        Err(InstallError::InvalidArgument)
    );
    assert_eq!(
        plan_run_setup(Some(&w("winver.exe")), Some(&w("Install")), None, 0, &env),
        Err(InstallError::InvalidArgument)
    );
}

// test_LaunchINFSectionEx: an absolute INF with an invalid relative CAB name is accepted, and
// the CAB name is resolved against the INF directory.
#[test]
fn launch_inf_section_ex_absolute_inf_with_relative_cab_is_accepted() {
    let parsed =
        parse_launch_inf_section_ex(&w(r"C:\dir\test.inf,DefaultInstall,c:imacab.cab,4")).unwrap();
    assert_eq!(
        parsed,
        LaunchInfSectionEx {
            inf: Some(w(r"C:\dir\test.inf")),
            section: Some(w("DefaultInstall")),
            cab: Some(w("c:imacab.cab")),
            flags: Some(4),
            source_dir: Some(w(r"C:\dir\")),
        }
    );
}

// test_LaunchINFSectionEx: quoted parameters may contain commas.
#[test]
fn launch_inf_section_ex_quoted_parameters_keep_embedded_commas() {
    let parsed = parse_launch_inf_section_ex(&w(
        r#""C:\dir\test.inf","DefaultInstall","c:,imacab.cab","4""#,
    ))
    .unwrap();
    assert_eq!(parsed.cab, Some(w("c:,imacab.cab")));
    assert_eq!(parsed.flags, Some(4));
    assert_eq!(parsed.source_dir, Some(w(r"C:\dir\")));
}

// test_LaunchINFSectionEx: a relative INF with a relative CAB is E_INVALIDARG.
#[test]
fn launch_inf_section_ex_relative_inf_and_cab_is_invalid() {
    assert_eq!(
        parse_launch_inf_section_ex(&w("test.inf,DefaultInstall,c:imacab.cab,4")),
        Err(InvalidLaunchInfSectionEx)
    );
}

// test_RegisterOCXs: `@`-prefixed registrations are not registered.
#[test]
fn register_ocx_at_prefixed_entries_are_skipped() {
    assert!(!should_register_ocx(Some(&w("@winetest_selfreg.ocx"))));
    assert!(!should_register_ocx(Some(&w("@nonexistent.ocx"))));
}

// test_AdvInstallFile: NULL source directory, source file or destination directory is
// E_INVALIDARG; the destination file name is not part of the check.
#[test]
fn adv_install_file_rejects_null_source_or_destination_directory() {
    let dir = w(r"C:\CURR");
    let source = w("source.txt");
    let dest = w(r"C:\CURR\dest");
    assert_eq!(
        check_adv_install_file_args(None, None, Some(dest.as_slice())),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_adv_install_file_args(Some(dir.as_slice()), None, Some(dest.as_slice())),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_adv_install_file_args(Some(dir.as_slice()), Some(source.as_slice()), None),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(
        check_adv_install_file_args(
            Some(dir.as_slice()),
            Some(source.as_slice()),
            Some(dest.as_slice())
        ),
        Ok(())
    );
}

// delnode_test: DelNode with a NULL or empty pathname returns E_FAIL without deleting.
#[test]
fn del_node_null_or_empty_pathname_fails_without_deleting() {
    let empty: &[u16] = &[];
    for filename in [None, Some(empty)] {
        let mut deleted = false;
        assert_eq!(
            del_node_with(filename, 0, |_, _| {
                deleted = true;
                Ok(())
            }),
            Err(AdvpackError::Failed)
        );
        assert!(!deleted);
    }
}

// test_AddDelBackupEntry: a NULL file list, or one whose first name is empty, is S_OK and
// writes no INI entries.
#[test]
fn backup_entry_null_or_empty_file_list_writes_nothing() {
    assert_eq!(backup_entry_operations(None, 1), Some(Vec::new()));
    assert_eq!(
        backup_entry_operations(Some(&[Some("")]), 1),
        Some(Vec::new())
    );
}

// test_AddDelBackupEntry: with neither AADBE flag, each listed entry is removed from the INI.
#[test]
fn backup_entry_without_flags_removes_each_entry() {
    let files = [Some("one"), Some("two"), Some("three")];
    assert_eq!(
        backup_entry_operations(Some(&files), 0),
        Some(vec![
            ("one", BackupEntryOperation::Delete),
            ("two", BackupEntryOperation::Delete),
            ("three", BackupEntryOperation::Delete),
        ])
    );
}

// translateinfstringex_test: CloseINFEngine(NULL) is E_INVALIDARG; an open handle closes with S_OK.
#[test]
fn close_inf_engine_rejects_null_handle() {
    assert_eq!(
        check_close_inf_engine(false),
        Err(AdvpackError::InvalidArgument)
    );
    assert_eq!(check_close_inf_engine(true), Ok(()));
}
