//! Button state, uninstall dispatch, support information, and install filter from Wine
//! `appwiz.c`: `UpdateButtons`, `run_uninstaller`, `SetInfoDialogText`,
//! `SupportInfoDlgProc`, and `InstallProgram`, with the English strings from `appwiz.rc`.

use mpf_appwiz_cpl::{
    button_state, format_first_string, info_field_text, install_program_filter, run_uninstaller,
    support_info, AppList, AppWizMessage, ButtonState, RegKey, RegRoot, RegValue, UninstallButton,
    UninstallOutcome, REG_SZ,
};
use std::cell::RefCell;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn load(subkeys: &[(&str, RegKey)]) -> AppList {
    let mut list = AppList::default();
    list.refresh(false, |root| {
        (root == RegRoot::CurrentUser).then(|| {
            subkeys
                .iter()
                .map(|(name, key)| (units(name), key.clone()))
                .collect()
        })
    });
    list
}

fn alpha(path_modify: Option<&str>) -> RegKey {
    let key = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with("UninstallString", RegValue::sz("uninstall.exe"));
    match path_modify {
        Some(path) => key.with("ModifyPath", RegValue::sz(path)),
        None => key,
    }
}

fn two_apps() -> AppList {
    load(&[
        ("{with-modify}", alpha(Some("modify.exe"))),
        (
            "{plain}",
            RegKey::default()
                .with("DisplayName", RegValue::sz("Beta"))
                .with("UninstallString", RegValue::sz("beta.exe")),
        ),
    ])
}

#[derive(Default)]
struct Calls {
    started: RefCell<Vec<Vec<u16>>>,
    asked: RefCell<Vec<(Vec<u16>, Vec<u16>)>>,
}

fn run(
    list: &AppList,
    id: i32,
    button: UninstallButton,
    start_ok: bool,
    confirm_ok: bool,
) -> (UninstallOutcome, Calls) {
    let calls = Calls::default();
    let outcome = run_uninstaller(
        list,
        id,
        button,
        |command| {
            calls.started.borrow_mut().push(command.to_vec());
            start_ok
        },
        |message, title| {
            calls
                .asked
                .borrow_mut()
                .push((message.to_vec(), title.to_vec()));
            confirm_ok
        },
    );
    (outcome, calls)
}

const FAILED_REMOVE: &str = "Unable to execute the uninstaller, 'uninstall.exe'. Do you want to remove the uninstall entry for this program from the registry?";

#[test]
fn button_state_without_selection_leaves_label_and_disables_actions() {
    assert_eq!(
        button_state(&two_apps(), None),
        ButtonState {
            add_remove_label: None,
            add_remove_enabled: false,
            support_enabled: false,
            modify_enabled: false,
        }
    );
}

#[test]
fn button_state_with_modify_path_says_remove_and_enables_modify() {
    assert_eq!(
        button_state(&two_apps(), Some(0)),
        ButtonState {
            add_remove_label: Some(AppWizMessage::Remove),
            add_remove_enabled: true,
            support_enabled: true,
            modify_enabled: true,
        }
    );
}

#[test]
fn button_state_without_modify_path_says_modify_remove_and_disables_modify() {
    assert_eq!(
        button_state(&two_apps(), Some(1)),
        ButtonState {
            add_remove_label: Some(AppWizMessage::ModifyRemove),
            add_remove_enabled: true,
            support_enabled: true,
            modify_enabled: false,
        }
    );
}

#[test]
fn button_state_for_unknown_selected_id_keeps_label_and_disables_modify() {
    assert_eq!(
        button_state(&two_apps(), Some(9)),
        ButtonState {
            add_remove_label: None,
            add_remove_enabled: true,
            support_enabled: true,
            modify_enabled: false,
        }
    );
}

#[test]
fn uninstall_of_unknown_id_does_nothing() {
    let (outcome, calls) = run(&two_apps(), 9, UninstallButton::Remove, true, true);
    assert_eq!(outcome, UninstallOutcome::NotFound);
    assert!(calls.started.borrow().is_empty());
    assert!(calls.asked.borrow().is_empty());
}

#[test]
fn remove_starts_the_uninstall_command_and_skips_the_prompt() {
    let (outcome, calls) = run(&two_apps(), 0, UninstallButton::Remove, true, false);
    assert_eq!(outcome, UninstallOutcome::Started);
    assert_eq!(*calls.started.borrow(), vec![units("uninstall.exe")]);
    assert!(calls.asked.borrow().is_empty());
}

#[test]
fn modify_starts_the_modify_command() {
    let (outcome, calls) = run(&two_apps(), 0, UninstallButton::Modify, true, false);
    assert_eq!(outcome, UninstallOutcome::Started);
    assert_eq!(*calls.started.borrow(), vec![units("modify.exe")]);
}

#[test]
fn modify_without_modify_command_never_reaches_the_host() {
    let (outcome, calls) = run(&two_apps(), 1, UninstallButton::Modify, true, true);
    assert_eq!(outcome, UninstallOutcome::NoModifyCommand);
    assert!(calls.started.borrow().is_empty());
    assert!(calls.asked.borrow().is_empty());
}

#[test]
fn failed_start_prompts_with_the_uninstall_path_and_title() {
    let (outcome, calls) = run(&two_apps(), 0, UninstallButton::Remove, false, true);
    assert_eq!(outcome, UninstallOutcome::Failed { remove_entry: true });
    let asked = calls.asked.borrow();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, units(FAILED_REMOVE));
    assert_eq!(asked[0].1, units("Alpha"));
}

#[test]
fn failed_modify_message_names_the_uninstall_path_not_the_modify_command() {
    let (outcome, calls) = run(&two_apps(), 0, UninstallButton::Modify, false, false);
    assert_eq!(
        outcome,
        UninstallOutcome::Failed {
            remove_entry: false
        }
    );
    let asked = calls.asked.borrow();
    assert_eq!(asked[0].0, units(FAILED_REMOVE));
    assert!(!String::from_utf16_lossy(&asked[0].0).contains("modify.exe"));
}

#[test]
fn declining_the_prompt_keeps_the_registry_entry() {
    let (outcome, calls) = run(&two_apps(), 0, UninstallButton::Remove, false, false);
    assert_eq!(
        outcome,
        UninstallOutcome::Failed {
            remove_entry: false
        }
    );
    assert_eq!(calls.asked.borrow().len(), 1);
}

#[test]
fn english_strings_match_appwiz_rc() {
    assert_eq!(AppWizMessage::Remove.text(), "&Remove");
    assert_eq!(AppWizMessage::ModifyRemove.text(), "&Modify/Remove");
    assert_eq!(AppWizMessage::NotSpecified.text(), "Not specified");
    assert_eq!(
        AppWizMessage::UninstallFailed.text(),
        "Unable to execute the uninstaller, '%s'. Do you want to remove the uninstall entry for this program from the registry?"
    );
    assert_eq!(
        AppWizMessage::FilterInstalls.text(),
        "Installation programs"
    );
    assert_eq!(AppWizMessage::FilterPrograms.text(), "Programs (*.exe)");
    assert_eq!(AppWizMessage::FilterAll.text(), "All files (*.*)");
}

#[test]
fn format_first_string_replaces_only_the_first_placeholder() {
    assert_eq!(
        format_first_string("a %s b %s", &units("X")),
        units("a X b %s")
    );
    assert_eq!(format_first_string("plain", &units("X")), units("plain"));
    assert_eq!(
        format_first_string("[%s]", &[b'X' as u16, 0, b'Y' as u16]),
        units("[X]")
    );
}

#[test]
fn info_field_text_without_key_shows_the_field_text_or_the_alternative() {
    assert_eq!(info_field_text(None, None, "alt"), units("alt"));
    assert_eq!(
        info_field_text(None, Some(&units("Text")), "alt"),
        units("Text")
    );
    assert_eq!(info_field_text(None, Some(&[]), "alt"), units("alt"));
    assert_eq!(info_field_text(None, Some(&[0, 0x78]), "alt"), units("alt"));
}

#[test]
fn info_field_text_with_key_reads_the_named_value() {
    let key = RegKey::default()
        .with("", RegValue::sz("Default"))
        .with("ContactValue", RegValue::sz("Jane"))
        .with("Blank", RegValue::sz(""))
        .with("Leading", RegValue::new(REG_SZ, vec![0, 0, 0x78, 0]))
        .with("Number", RegValue::dword(0x41));

    assert_eq!(info_field_text(Some(&key), None, "alt"), units("Default"));
    assert_eq!(
        info_field_text(Some(&key), Some(&units("ContactValue")), "alt"),
        units("Jane")
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("contactvalue")), "alt"),
        units("Jane")
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("Missing")), "alt"),
        units("alt")
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("Blank")), "alt"),
        units("alt")
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("Leading")), "alt"),
        units("alt")
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("Number")), "alt"),
        units("A")
    );
}

#[test]
fn info_field_text_accepts_2048_bytes_and_rejects_more() {
    let fits: Vec<u8> = std::iter::repeat_n(b'x', 1023)
        .flat_map(|byte| [byte, 0])
        .chain([0, 0])
        .collect();
    let too_big: Vec<u8> = std::iter::repeat_n(b'x', 2048)
        .flat_map(|byte| [byte, 0])
        .chain([0])
        .collect();
    let key = RegKey::default()
        .with("Fits", RegValue::new(REG_SZ, fits))
        .with("TooBig", RegValue::new(REG_SZ, too_big));

    assert_eq!(
        info_field_text(Some(&key), Some(&units("Fits")), "alt"),
        vec![b'x' as u16; 1023]
    );
    assert_eq!(
        info_field_text(Some(&key), Some(&units("TooBig")), "alt"),
        units("alt")
    );
}

#[test]
fn support_info_label_names_the_program_title() {
    let list = load(&[("{ABC}", alpha(None))]);
    let info = support_info(&list.entries()[0], None);
    assert_eq!(
        info.label,
        units("The following information can be used to get technical support for Alpha:")
    );
}

#[test]
fn support_info_without_key_shows_fields_verbatim_or_not_specified() {
    let key = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with("UninstallString", RegValue::sz("uninstall.exe"))
        .with("Publisher", RegValue::sz("Acme"))
        .with("Contact", RegValue::sz("ContactValue"))
        .with("DisplayVersion", RegValue::sz("1.0"));
    let list = load(&[("{ABC}", key)]);
    let app = &list.entries()[0];
    let info = support_info(app, None);
    assert_eq!(info.publisher, units("Acme"));
    assert_eq!(info.version, units("1.0"));
    assert_eq!(info.contact, units("Not specified"));
    assert_eq!(info.support_link, units("Not specified"));
    assert_eq!(info.telephone, units("Not specified"));
    assert_eq!(info.readme, units("Not specified"));
    assert_eq!(info.update_info, units("Not specified"));
    assert_eq!(info.comments, units("Not specified"));
}

#[test]
fn support_info_with_key_reads_value_names_from_the_key() {
    let key = RegKey::default()
        .with("DisplayName", RegValue::sz("Alpha"))
        .with("UninstallString", RegValue::sz("uninstall.exe"))
        .with("Publisher", RegValue::sz("Acme"))
        .with("Contact", RegValue::sz("ContactValue"))
        .with("HelpLink", RegValue::sz("HelpValue"))
        .with("ContactValue", RegValue::sz("Jane"))
        .with("HelpValue", RegValue::sz("https://example.invalid/help"));
    let list = load(&[("{ABC}", key.clone())]);
    let info = support_info(&list.entries()[0], Some(&key));
    assert_eq!(info.publisher, units("Acme"));
    assert_eq!(info.contact, units("Jane"));
    assert_eq!(info.support_link, units("https://example.invalid/help"));
    assert_eq!(info.telephone, units("Not specified"));
}

#[test]
fn install_program_filter_lists_patterns_then_double_nul() {
    let expected = "Installation programs\0*instal*.exe;*setup*.exe;*.msi\0Programs (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0";
    assert_eq!(install_program_filter(), units(expected));
}

#[test]
fn install_program_filter_fits_in_max_path() {
    assert!(install_program_filter().len() < 260);
}
