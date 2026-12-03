//! Registry reads and application list entries, from `ReadApplicationsFromRegistry`,
//! `ResetApplicationList`, `AddApplicationsToList`, and `get_reg_str` in Wine `appwiz.c`.

use mpf_appwiz_cpl::{
    uninstall_roots, AppInfo, AppList, RegKey, RegRoot, RegValue, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
};
use std::cell::RefCell;

const REG_BINARY: u32 = 3;
const REG_QWORD: u32 = 11;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn sz_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn owned(subkeys: &[(&str, RegKey)]) -> Vec<(Vec<u16>, RegKey)> {
    subkeys
        .iter()
        .map(|(name, key)| (units(name), key.clone()))
        .collect()
}

fn base() -> RegKey {
    RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with("UninstallString", RegValue::sz("uninstall.exe"))
}

fn load(subkeys: &[(&str, RegKey)]) -> AppList {
    let mut list = AppList::default();
    list.refresh(false, |root| {
        (root == RegRoot::CurrentUser).then(|| owned(subkeys))
    });
    list
}

fn only(key: RegKey) -> AppList {
    load(&[("{ABC}", key)])
}

fn app(list: &AppList) -> &AppInfo {
    &list.entries()[0]
}

fn ids(list: &AppList) -> Vec<i32> {
    list.entries().iter().map(|entry| entry.id).collect()
}

fn title(app: &AppInfo) -> String {
    String::from_utf16_lossy(&app.title)
}

#[test]
fn uninstall_roots_follow_wine_order_and_wow_entry_is_64_bit_only() {
    assert_eq!(
        uninstall_roots(false),
        vec![RegRoot::LocalMachine, RegRoot::CurrentUser]
    );
    assert_eq!(
        uninstall_roots(true),
        vec![
            RegRoot::LocalMachine,
            RegRoot::LocalMachineWow6432,
            RegRoot::CurrentUser
        ]
    );
}

#[test]
fn refresh_opens_each_root_once_in_order_and_skips_failed_opens() {
    let opened = RefCell::new(Vec::new());
    let mut list = AppList::default();
    list.refresh(true, |root| {
        opened.borrow_mut().push(root);
        (root == RegRoot::LocalMachineWow6432).then(|| owned(&[("{WOW}", base())]))
    });
    assert_eq!(*opened.borrow(), uninstall_roots(true));
    assert_eq!(list.entries().len(), 1);
    assert_eq!(app(&list).root, RegRoot::LocalMachineWow6432);
}

#[test]
fn entry_records_its_root_subkey_name_and_title() {
    let list = only(base());
    let app = app(&list);
    assert_eq!(app.root, RegRoot::CurrentUser);
    assert_eq!(app.reg_key, units("{ABC}"));
    assert_eq!(title(app), "Alpha");
    assert_eq!(app.path, units("uninstall.exe"));
}

#[test]
fn system_component_dword_one_hides_entry_without_consuming_an_id() {
    let hidden = base().with("SystemComponent", RegValue::dword(1));
    let list = load(&[("{hidden}", hidden), ("{shown}", base())]);
    assert_eq!(ids(&list), vec![0]);
    assert_eq!(app(&list).reg_key, units("{shown}"));
}

#[test]
fn system_component_shows_entry_unless_it_is_dword_one() {
    let values = [
        RegValue::dword(0),
        RegValue::dword(2),
        RegValue::sz("1"),
        RegValue::new(REG_DWORD, vec![1, 0, 0, 0, 0, 0, 0, 0]),
    ];
    for value in values {
        let list = only(base().with("SystemComponent", value));
        assert_eq!(ids(&list), vec![0]);
    }
}

#[test]
fn display_name_of_any_type_marks_the_entry_present() {
    let dword = RegKey::default()
        .with("DisplayName", RegValue::dword(0x41))
        .with("UninstallString", RegValue::sz("u.exe"));
    assert_eq!(title(app(&only(dword))), "A");

    let binary = RegKey::default()
        .with("DisplayName", RegValue::new(REG_BINARY, vec![0x42, 0]))
        .with("UninstallString", RegValue::sz("u.exe"));
    assert_eq!(title(app(&only(binary))), "B");
}

#[test]
fn raw_name_data_is_read_as_utf16_up_to_the_first_nul_and_odd_tail_is_dropped() {
    let key = RegKey::default()
        .with(
            "DisplayName",
            RegValue::new(REG_SZ, vec![0x41, 0, 0, 0, 0x42]),
        )
        .with("UninstallString", RegValue::sz("u.exe"));
    assert_eq!(title(app(&only(key))), "A");
}

#[test]
fn entry_without_display_name_is_skipped_without_consuming_an_id() {
    let no_name = RegKey::default().with("UninstallString", RegValue::sz("u.exe"));
    let list = load(&[("{nameless}", no_name), ("{ok}", base())]);
    assert_eq!(ids(&list), vec![0]);
    assert_eq!(app(&list).reg_key, units("{ok}"));
}

#[test]
fn value_names_match_ascii_case_insensitively() {
    let key = RegKey::default()
        .with("displayname", RegValue::sz("Alpha"))
        .with("UNINSTALLSTRING", RegValue::sz("uninstall.exe"));
    let list = only(key);
    assert_eq!(title(app(&list)), "Alpha");
    assert_eq!(app(&list).path, units("uninstall.exe"));
}

#[test]
fn windows_installer_dword_one_builds_msi_remove_and_modify_commands() {
    let key = base().with("WindowsInstaller", RegValue::dword(1));
    let list = only(key);
    assert_eq!(app(&list).path, units("msiexec /x{ABC}"));
    assert_eq!(app(&list).path_modify, Some(units("msiexec /i{ABC}")));
}

#[test]
fn windows_installer_other_values_fall_back_to_uninstall_string() {
    let values = [
        RegValue::dword(0),
        RegValue::sz("1"),
        RegValue::new(REG_DWORD, vec![1, 0, 0, 0, 0, 0, 0, 0]),
    ];
    for value in values {
        let list = only(base().with("WindowsInstaller", value));
        assert_eq!(app(&list).path, units("uninstall.exe"));
        assert_eq!(app(&list).path_modify, None);
    }
}

#[test]
fn uninstall_string_is_taken_raw_and_truncated_at_its_first_nul() {
    let expand = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with(
            "UninstallString",
            RegValue::new(REG_EXPAND_SZ, sz_bytes("%SystemRoot%\\u.exe")),
        );
    assert_eq!(app(&only(expand)).path, units("%SystemRoot%\\u.exe"));

    let embedded = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with(
            "UninstallString",
            RegValue::new(REG_SZ, vec![0x41, 0, 0, 0, 0x42, 0, 0, 0]),
        );
    assert_eq!(app(&only(embedded)).path, units("A"));
}

#[test]
fn empty_uninstall_string_is_kept_as_an_empty_command() {
    let key = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with("UninstallString", RegValue::new(REG_SZ, Vec::new()));
    let list = only(key);
    assert_eq!(ids(&list), vec![0]);
    assert!(app(&list).path.is_empty());
}

#[test]
fn entry_without_any_command_is_skipped_without_consuming_an_id() {
    let no_command = RegKey::default().with("DisplayName", RegValue::sz("Silent"));
    let list = load(&[("{silent}", no_command), ("{ok}", base())]);
    assert_eq!(ids(&list), vec![0]);
    assert_eq!(app(&list).reg_key, units("{ok}"));
}

#[test]
fn modify_path_is_taken_raw_from_any_type() {
    let key = base().with("ModifyPath", RegValue::new(REG_BINARY, vec![0x4D, 0]));
    assert_eq!(app(&only(key)).path_modify, Some(units("M")));
}

#[test]
fn empty_modify_path_is_kept_as_an_empty_modify_command() {
    let key = base().with("ModifyPath", RegValue::new(REG_SZ, Vec::new()));
    assert_eq!(app(&only(key)).path_modify, Some(Vec::new()));
}

#[test]
fn modify_path_is_absent_without_modify_value_or_msi() {
    assert_eq!(app(&only(base())).path_modify, None);
}

#[test]
fn msi_modify_command_wins_over_modify_path() {
    let key = base()
        .with("ModifyPath", RegValue::sz("modify.exe"))
        .with("WindowsInstaller", RegValue::dword(1));
    assert_eq!(app(&only(key)).path_modify, Some(units("msiexec /i{ABC}")));
}

#[test]
fn no_modify_hides_the_modify_command() {
    let cases = [
        RegValue::dword(1),
        RegValue::new(REG_DWORD, vec![1, 0, 0, 0]),
        RegValue::sz("1"),
        RegValue::new(REG_BINARY, vec![1]),
        RegValue::new(REG_BINARY, vec![1, 0, 0, 0]),
    ];
    for value in cases {
        let key = base()
            .with("ModifyPath", RegValue::sz("modify.exe"))
            .with("NoModify", value);
        assert_eq!(app(&only(key)).path_modify, None);
    }
}

#[test]
fn no_modify_zero_or_unreadable_keeps_the_modify_command() {
    let cases = [
        RegValue::dword(0),
        RegValue::sz("0"),
        RegValue::sz(""),
        RegValue::sz("10"),
        RegValue::new(REG_BINARY, vec![0, 0]),
        RegValue::new(REG_QWORD, vec![1, 0, 0, 0, 0, 0, 0, 0]),
    ];
    for value in cases {
        let key = base()
            .with("ModifyPath", RegValue::sz("modify.exe"))
            .with("NoModify", value);
        assert_eq!(app(&only(key)).path_modify, Some(units("modify.exe")));
    }
}

#[test]
fn no_modify_hides_msi_modify_command_but_keeps_remove_command() {
    let key = base()
        .with("WindowsInstaller", RegValue::dword(1))
        .with("NoModify", RegValue::dword(1));
    let list = only(key);
    assert_eq!(app(&list).path, units("msiexec /x{ABC}"));
    assert_eq!(app(&list).path_modify, None);
}

#[test]
fn display_icon_splits_name_and_index_at_the_first_comma() {
    let cases: [(Option<&str>, Option<&str>, i32); 14] = [
        (None, None, 0),
        (Some(""), None, 0),
        (Some("app.exe,3"), Some("app.exe"), 3),
        (Some("app.exe"), Some("app.exe"), 0),
        (Some(",5"), Some(""), 5),
        (Some("app.exe, 12"), Some("app.exe"), 12),
        (Some("app.exe,\t\r\n+7"), Some("app.exe"), 7),
        (Some("app.exe,-4"), Some("app.exe"), -4),
        (Some("app.exe,7z"), Some("app.exe"), 7),
        (Some("app.exe,abc"), Some("app.exe"), 0),
        (Some("app.exe,-"), Some("app.exe"), 0),
        (Some("app.exe,99999999999"), Some("app.exe"), i32::MAX),
        (Some("app.exe,-99999999999"), Some("app.exe"), i32::MIN),
        (Some("a,1,2"), Some("a"), 1),
    ];
    for (data, icon, index) in cases {
        let key = match data {
            None => base(),
            Some(text) => {
                let value = if text.is_empty() {
                    RegValue::new(REG_SZ, Vec::new())
                } else {
                    RegValue::sz(text)
                };
                base().with("DisplayIcon", value)
            }
        };
        let list = only(key);
        assert_eq!(app(&list).icon, icon.map(units), "DisplayIcon {data:?}");
        assert_eq!(app(&list).icon_index, index, "DisplayIcon {data:?}");
    }
}

#[test]
fn text_fields_are_read_only_when_they_are_reg_sz() {
    let names = [
        "Publisher",
        "DisplayVersion",
        "Contact",
        "HelpLink",
        "HelpTelephone",
        "Readme",
        "URLUpdateInfo",
        "Comments",
    ];
    let mut key = base();
    for name in names {
        key = key.with(name, RegValue::sz(&format!("{name}-text")));
    }
    let list = only(key);
    let app = app(&list);
    assert_eq!(app.publisher, Some(units("Publisher-text")));
    assert_eq!(app.version, Some(units("DisplayVersion-text")));
    assert_eq!(app.contact, Some(units("Contact-text")));
    assert_eq!(app.help_link, Some(units("HelpLink-text")));
    assert_eq!(app.help_telephone, Some(units("HelpTelephone-text")));
    assert_eq!(app.readme, Some(units("Readme-text")));
    assert_eq!(app.url_update_info, Some(units("URLUpdateInfo-text")));
    assert_eq!(app.comments, Some(units("Comments-text")));
}

#[test]
fn text_field_of_another_type_is_absent_and_empty_reg_sz_is_present() {
    let key = base()
        .with("Publisher", RegValue::dword(1))
        .with("Comments", RegValue::new(REG_BINARY, vec![0x41, 0]))
        .with("Contact", RegValue::new(REG_SZ, Vec::new()));
    let list = only(key);
    let app = app(&list);
    assert_eq!(app.publisher, None);
    assert_eq!(app.comments, None);
    assert_eq!(app.contact, Some(Vec::new()));
}

#[test]
fn ids_continue_across_refreshes_and_only_current_entries_are_found() {
    let mut list = AppList::default();
    list.refresh(false, |root| {
        (root == RegRoot::CurrentUser).then(|| owned(&[("{one}", base()), ("{two}", base())]))
    });
    assert_eq!(ids(&list), vec![0, 1]);

    list.refresh(false, |root| {
        (root == RegRoot::CurrentUser).then(|| owned(&[("{three}", base())]))
    });
    assert_eq!(ids(&list), vec![2]);
    assert!(list.find(0).is_none());
    assert!(list.find(1).is_none());
    assert_eq!(
        list.find(2).map(|app| app.reg_key.clone()),
        Some(units("{three}"))
    );
}

#[test]
fn empty_title_is_listed_only_when_visible_but_still_consumes_an_id() {
    let blank = RegKey::default()
        .with("DisplayName", RegValue::sz(""))
        .with("UninstallString", RegValue::sz("u.exe"));
    let list = load(&[("{blank}", blank), ("{ok}", base())]);
    assert_eq!(ids(&list), vec![0, 1]);
    let visible: Vec<i32> = list.visible().map(|app| app.id).collect();
    assert_eq!(visible, vec![1]);
}

#[test]
fn key_lookup_replaces_same_name_and_matches_ascii_only() {
    let key = RegKey::default()
        .with("DisplayName", RegValue::sz("First"))
        .with("displayname", RegValue::sz("Second"))
        .with("\u{c4}x", RegValue::sz("upper"));
    assert_eq!(
        key.value(&units("DISPLAYNAME")),
        key.value(&units("displayname"))
    );
    assert!(key.value(&units("\u{e4}x")).is_none());
    assert!(key.value(&units("\u{c4}x")).is_some());

    let wide = RegKey::default().with("\u{100}", RegValue::sz("wide"));
    assert!(wide.value(&units("\u{100}")).is_some());
    assert!(wide.value(&units("\u{101}")).is_none());

    let list = only(
        RegKey::default()
            .with("DisplayName", RegValue::sz("First"))
            .with("displayname", RegValue::sz("Second"))
            .with("UninstallString", RegValue::sz("u.exe")),
    );
    assert_eq!(title(app(&list)), "Second");
}

#[test]
fn name_lookup_of_the_empty_name_reads_the_default_value() {
    let key = RegKey::default().with("", RegValue::sz("Default"));
    assert!(key.value(&[]).is_some());
    assert!(RegKey::default().value(&[]).is_none());
}
