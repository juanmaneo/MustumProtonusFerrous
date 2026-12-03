use crate::c_str;
use crate::registry::{uninstall_roots, RegKey, RegRoot, RegValue};

/// One uninstall entry, the `APPINFO` of `appwiz.c`. Text is UTF-16 without its NUL. `path` is
/// the uninstall command, and `path_modify` is the modify command when there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    pub id: i32,
    pub root: RegRoot,
    pub reg_key: Vec<u16>,
    pub title: Vec<u16>,
    pub path: Vec<u16>,
    pub path_modify: Option<Vec<u16>>,
    pub icon: Option<Vec<u16>>,
    pub icon_index: i32,
    pub publisher: Option<Vec<u16>>,
    pub version: Option<Vec<u16>>,
    pub contact: Option<Vec<u16>>,
    pub help_link: Option<Vec<u16>>,
    pub help_telephone: Option<Vec<u16>>,
    pub readme: Option<Vec<u16>>,
    pub url_update_info: Option<Vec<u16>>,
    pub comments: Option<Vec<u16>>,
}

/// The application list. Entries are replaced on each `refresh`, but the id counter continues,
/// as Wine's `static int id` does.
#[derive(Debug, Default)]
pub struct AppList {
    entries: Vec<AppInfo>,
    next_id: i32,
}

impl AppList {
    /// `ResetApplicationList`: replaces the entries with those read from each root in
    /// `uninstall_roots(is_64bit)` order. `open` returns the subkey names and keys under a root,
    /// or `None` when the root cannot be opened. Such a root is skipped.
    pub fn refresh(
        &mut self,
        is_64bit: bool,
        mut open: impl FnMut(RegRoot) -> Option<Vec<(Vec<u16>, RegKey)>>,
    ) {
        self.entries.clear();
        for root in uninstall_roots(is_64bit) {
            let Some(subkeys) = open(root) else {
                continue;
            };
            for (reg_key, key) in subkeys {
                if let Some(app) = read_app(root, &reg_key, &key, self.next_id) {
                    self.entries.push(app);
                    self.next_id = self.next_id.wrapping_add(1);
                }
            }
        }
    }

    pub fn entries(&self) -> &[AppInfo] {
        &self.entries
    }

    /// The entry with `id`, including entries with an empty title that are not listed.
    pub fn find(&self, id: i32) -> Option<&AppInfo> {
        self.entries.iter().find(|app| app.id == id)
    }

    /// The entries `AddApplicationsToList` lists, which skips empty titles.
    pub fn visible(&self) -> impl Iterator<Item = &AppInfo> {
        self.entries.iter().filter(|app| !app.title.is_empty())
    }
}

/// `ReadApplicationsFromRegistry` for one subkey. `None` means the entry is skipped and does not
/// use an id. Each registry value is read as Wine reads it.
fn read_app(root: RegRoot, reg_key: &[u16], key: &RegKey, id: i32) -> Option<AppInfo> {
    if key
        .get("SystemComponent")
        .is_some_and(RegValue::is_dword_one)
    {
        return None;
    }
    let title = key.get("DisplayName")?.units();
    let reg_key = c_str(reg_key).to_vec();
    let is_msi = key
        .get("WindowsInstaller")
        .is_some_and(RegValue::is_dword_one);
    let path = if is_msi {
        msi_command("msiexec /x", &reg_key)
    } else {
        key.get("UninstallString")?.units()
    };

    let path_modify = if no_modify(key) {
        None
    } else if is_msi {
        Some(msi_command("msiexec /i", &reg_key))
    } else {
        key.get("ModifyPath").map(RegValue::units)
    };

    let (icon, icon_index) = match key.get("DisplayIcon") {
        Some(value) if value.data_len() > 0 => parse_display_icon(&value.units()),
        _ => (None, 0),
    };

    let text = |name: &str| key.get(name).and_then(RegValue::sz_units);
    Some(AppInfo {
        id,
        root,
        reg_key,
        title,
        path,
        path_modify,
        icon,
        icon_index,
        publisher: text("Publisher"),
        version: text("DisplayVersion"),
        contact: text("Contact"),
        help_link: text("HelpLink"),
        help_telephone: text("HelpTelephone"),
        readme: text("Readme"),
        url_update_info: text("URLUpdateInfo"),
        comments: text("Comments"),
    })
}

fn msi_command(prefix: &str, reg_key: &[u16]) -> Vec<u16> {
    let mut command: Vec<u16> = prefix.encode_utf16().collect();
    command.extend_from_slice(reg_key);
    command
}

/// The `NoModify` flag. Wine reads it into a zeroed `DWORD`. A `REG_SZ` is a flag only if its
/// first character is `'1'`, because some installers write one. Other types are a flag when
/// nonzero. Missing values and data over four bytes are not flags.
fn no_modify(key: &RegKey) -> bool {
    let Some(value) = key.get("NoModify") else {
        return false;
    };
    let Some(buffer) = value.dword_buffer() else {
        return false;
    };
    if value.is_sz() {
        buffer[0] == b'1'
    } else {
        u32::from_le_bytes(buffer) != 0
    }
}

/// `DisplayIcon` split at its first comma. The index is `wcstol` of the text after the comma, or
/// 0 when there is no comma.
fn parse_display_icon(text: &[u16]) -> (Option<Vec<u16>>, i32) {
    match text.iter().position(|&unit| unit == u16::from(b',')) {
        Some(comma) => (
            Some(text[..comma].to_vec()),
            parse_icon_index(&text[comma + 1..]),
        ),
        None => (Some(text.to_vec()), 0),
    }
}

/// `wcstol(text, NULL, 10)` for the `DisplayIcon` index. Leading ASCII white space is skipped,
/// then one optional sign, then ASCII decimal digits. The result saturates to the `LONG` range.
/// Wine's locale-dependent white space and digits are not modeled.
fn parse_icon_index(text: &[u16]) -> i32 {
    let mut rest = text;
    while let Some((&first, tail)) = rest.split_first() {
        if !matches!(first, 0x09..=0x0D | 0x20) {
            break;
        }
        rest = tail;
    }
    let negative = match rest.first() {
        Some(&unit) if unit == u16::from(b'-') => {
            rest = &rest[1..];
            true
        }
        Some(&unit) if unit == u16::from(b'+') => {
            rest = &rest[1..];
            false
        }
        _ => false,
    };
    let zero = u16::from(b'0');
    let nine = u16::from(b'9');
    let magnitude = rest
        .iter()
        .take_while(|&&unit| (zero..=nine).contains(&unit))
        .fold(0i64, |value, &unit| {
            value
                .saturating_mul(10)
                .saturating_add(i64::from(unit - zero))
        });
    let value = if negative { -magnitude } else { magnitude };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
