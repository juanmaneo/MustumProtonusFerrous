use crate::apps::{AppInfo, AppList};
use crate::c_str;
use crate::registry::{RegKey, RegValue};

/// `MAX_STRING_LEN` of `appwiz.c` (1024 WCHARs). `SetInfoDialogText` reads a registry value into
/// a buffer of this size, so a value of more bytes fails with `ERROR_MORE_DATA`.
const INFO_BUFFER_BYTES: usize = 1024 * 2;

const SUPPORT_LABEL: &str =
    "The following information can be used to get technical support for %s:";

/// The English strings `appwiz.rc` provides to the dialogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppWizMessage {
    /// `IDC_ADDREMOVE` text when the entry has a modify command.
    Remove,
    /// `IDC_ADDREMOVE` text when the entry has no modify command.
    ModifyRemove,
    /// `IDS_NOT_SPECIFIED`, shown for an empty or missing support field.
    NotSpecified,
    /// `IDS_UNINSTALL_FAILED`, the prompt after the uninstall command fails to start.
    UninstallFailed,
    /// `IDS_FILTER_INSTALLS`, the name of the installer filter.
    FilterInstalls,
    /// `IDS_FILTER_PROGRAMS`, the name of the executable filter.
    FilterPrograms,
    /// `IDS_FILTER_ALL`, the name of the all-files filter.
    FilterAll,
}

impl AppWizMessage {
    pub fn text(self) -> &'static str {
        match self {
            Self::Remove => "&Remove",
            Self::ModifyRemove => "&Modify/Remove",
            Self::NotSpecified => "Not specified",
            Self::UninstallFailed => {
                "Unable to execute the uninstaller, '%s'. Do you want to remove the uninstall entry for this program from the registry?"
            }
            Self::FilterInstalls => "Installation programs",
            Self::FilterPrograms => "Programs (*.exe)",
            Self::FilterAll => "All files (*.*)",
        }
    }
}

/// The state `UpdateButtons` sets for the selected entry. `add_remove_label` is `None` when the
/// label is left as it was, which happens when the selected id is not in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonState {
    pub add_remove_label: Option<AppWizMessage>,
    pub add_remove_enabled: bool,
    pub support_enabled: bool,
    pub modify_enabled: bool,
}

/// `UpdateButtons`. Modify is enabled and the button says Remove only when the entry has a modify
/// command. Without a selection, the Add/Remove and Support buttons are disabled.
pub fn button_state(list: &AppList, selected: Option<i32>) -> ButtonState {
    let Some(id) = selected else {
        return ButtonState {
            add_remove_label: None,
            add_remove_enabled: false,
            support_enabled: false,
            modify_enabled: false,
        };
    };
    let app = list.find(id);
    ButtonState {
        add_remove_label: match app {
            Some(app) if app.path_modify.is_some() => Some(AppWizMessage::Remove),
            Some(_) => Some(AppWizMessage::ModifyRemove),
            None => None,
        },
        add_remove_enabled: true,
        support_enabled: true,
        modify_enabled: app.is_some_and(|app| app.path_modify.is_some()),
    }
}

/// The button that started an uninstall. `Remove` runs `path` and `Modify` runs `path_modify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallButton {
    Remove,
    Modify,
}

/// What `run_uninstaller` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallOutcome {
    /// No entry has the id. Wine returns NULL and does nothing.
    NotFound,
    /// Modify was requested for an entry without a modify command. Wine passes NULL to
    /// `CreateProcessW` here, which fails in its path handling, so the port never starts it.
    NoModifyCommand,
    /// The command started. The host owns the process.
    Started,
    /// The command did not start. `remove_entry` is the answer to the prompt. When it is true,
    /// the host should delete the entry's registry key, which Wine does with `RegDeleteKeyW`.
    Failed { remove_entry: bool },
}

/// `run_uninstaller`. `start` receives the command and returns whether it started. If it did not,
/// `confirm` receives the failure message and the entry's title and returns the `IDYES` answer.
/// The message names the uninstall command even for Modify, as Wine does.
pub fn run_uninstaller(
    list: &AppList,
    id: i32,
    button: UninstallButton,
    start: impl FnOnce(&[u16]) -> bool,
    confirm: impl FnOnce(&[u16], &[u16]) -> bool,
) -> UninstallOutcome {
    let Some(app) = list.find(id) else {
        return UninstallOutcome::NotFound;
    };
    let command = match button {
        UninstallButton::Remove => app.path.as_slice(),
        UninstallButton::Modify => match app.path_modify.as_deref() {
            Some(command) => command,
            None => return UninstallOutcome::NoModifyCommand,
        },
    };
    if start(command) {
        return UninstallOutcome::Started;
    }
    let message = format_first_string(AppWizMessage::UninstallFailed.text(), &app.path);
    let remove_entry = confirm(&message, &app.title);
    UninstallOutcome::Failed { remove_entry }
}

/// `wsprintfW` with one `%s` argument. Only the first `%s` is replaced, and `arg` is read up to
/// its first NUL. A template without `%s` is returned unchanged.
pub fn format_first_string(template: &str, arg: &[u16]) -> Vec<u16> {
    let template: Vec<u16> = template.encode_utf16().collect();
    let placeholder = [u16::from(b'%'), u16::from(b's')];
    let Some(at) = template
        .windows(2)
        .position(|window| window == placeholder.as_slice())
    else {
        return template;
    };
    let mut text = template[..at].to_vec();
    text.extend_from_slice(c_str(arg));
    text.extend_from_slice(&template[at + placeholder.len()..]);
    text
}

/// `SetInfoDialogText` with a registry key. A key of `None` is Wine's NULL-`hKey` branch: the
/// field text is shown as is. A key of `Some` reads the value named by `field` (the default
/// value when `field` is `None`). Empty text, and any read that fails, shows `alt`. A value longer
/// than 2048 bytes fails, as in Wine's buffer of `MAX_STRING_LEN` WCHARs.
pub fn info_field_text(key: Option<&RegKey>, field: Option<&[u16]>, alt: &str) -> Vec<u16> {
    let text = match key {
        None => field.map(|field| c_str(field).to_vec()),
        Some(key) => key
            .value(field.map_or(&[][..], c_str))
            .filter(|value| value.data_len() <= INFO_BUFFER_BYTES)
            .map(RegValue::units),
    };
    or_alt(text, alt)
}

fn or_alt(text: Option<Vec<u16>>, alt: &str) -> Vec<u16> {
    match text {
        Some(text) if !text.is_empty() => text,
        _ => alt.encode_utf16().collect(),
    }
}

/// The text of the support dialog for one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportInfo {
    pub label: Vec<u16>,
    pub publisher: Vec<u16>,
    pub version: Vec<u16>,
    pub contact: Vec<u16>,
    pub support_link: Vec<u16>,
    pub telephone: Vec<u16>,
    pub readme: Vec<u16>,
    pub update_info: Vec<u16>,
    pub comments: Vec<u16>,
}

/// `SupportInfoDlgProc`'s `WM_INITDIALOG` text for `app`. `key` is the entry's uninstall key,
/// opened by the host. Wine opens `Software\...\Uninstall\<regkey>` relative to the root that
/// already points at the Uninstall key, so the open fails there and the key handle is
/// uninitialized. This port does not reproduce that. Without a key (`None`), the registry-read
/// fields show "Not specified", as they would if the read failed.
pub fn support_info(app: &AppInfo, key: Option<&RegKey>) -> SupportInfo {
    let not_specified = AppWizMessage::NotSpecified.text();
    let from_key = |field: Option<&[u16]>| match key {
        Some(key) => info_field_text(Some(key), field, not_specified),
        None => or_alt(None, not_specified),
    };
    SupportInfo {
        label: format_first_string(SUPPORT_LABEL, &app.title),
        publisher: info_field_text(None, app.publisher.as_deref(), not_specified),
        version: info_field_text(None, app.version.as_deref(), not_specified),
        contact: from_key(app.contact.as_deref()),
        support_link: from_key(app.help_link.as_deref()),
        telephone: from_key(app.help_telephone.as_deref()),
        readme: from_key(app.readme.as_deref()),
        update_info: from_key(app.url_update_info.as_deref()),
        comments: from_key(app.comments.as_deref()),
    }
}

/// The `lpstrFilter` of `InstallProgram`: each name and pattern is NUL-terminated, and the list
/// ends with an extra NUL. Wine writes it into a `MAX_PATH` buffer, and this length is below it.
pub fn install_program_filter() -> Vec<u16> {
    let mut filter = Vec::new();
    for (name, pattern) in [
        (
            AppWizMessage::FilterInstalls,
            "*instal*.exe;*setup*.exe;*.msi",
        ),
        (AppWizMessage::FilterPrograms, "*.exe"),
        (AppWizMessage::FilterAll, "*.*"),
    ] {
        filter.extend(name.text().encode_utf16());
        filter.push(0);
        filter.extend(pattern.encode_utf16());
        filter.push(0);
    }
    filter.push(0);
    filter
}
