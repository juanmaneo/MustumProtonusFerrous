//! Port of the portable logic in Wine's `dlls/aclui/aclui_main.c`.
//!
//! Ported:
//! - `get_sid_from_ace`: [`sid_from_ace`]
//! - `compute_access_masks`: [`compute_access_masks`], returning [`AccessMasks`]
//! - The row logic of `update_access_list`, with its `SI_ACCESS_GENERAL` filter and the
//!   `(mask & bits) == mask` test behind each X/- cell: [`access_rows`]
//! - Deterministic decision logic in `CreateSecurityPage` (including its reference counting),
//!   `EditSecurity`, `security_page_init_dlg` ([`security_page_init_plan`]), the `WM_NOTIFY`
//!   branch of `security_page_proc` ([`notify_decision`]), `security_page_callback`
//!   ([`security_page_callback_decision`]), `add_user` and `init_users` ([`page_users`]), the
//!   caption of `update_access_list` ([`permission_for_text`]), access-name loading, and
//!   `DllMain`.
//! - Constants and layouts from `resource.h`, `aclui.rc`, `aclui.spec`, `include/aclui.h`,
//!   `include/prsht.h`, `include/commctrl.h` and `include/winnt.h`.
//!
//! Skipped:
//! - `GetSecurityDescriptorDacl`, `GetAce`, `EqualSid`: OS security calls. The port takes the
//!   DACL as a slice and compares SIDs through `PartialEq`. The `GetAce` failure `break` is
//!   not modelled because a slice cannot fail.
//! - `get_sid_name` and `LookupAccountSidW`: the lookup is a callback argument of
//!   [`page_users`]. `load_formatstr` is reduced to the English `IDS_PERMISSION_FOR` text in
//!   [`permission_for_text`]. Listview insertion in `add_user` and the
//!   `GetSecurityDescriptorDacl` call in `init_users` are not modelled; the DACL is a slice.
//! - `init_access_list`'s `LoadStringW` buffer is modelled by [`access_list_rows_lenient`]: a
//!   failed load yields an empty row, and loaded text is cut to 255 UTF-16 units. The strict
//!   [`access_list_rows`] returns resource-load failures as errors instead.
//! - The `ImageList_*` and `LoadBitmapW` calls of `create_image_list`, dialog and control
//!   handling, `DWLP_USER` plumbing, `security_page_free`, and module plumbing (`aclui_instance`,
//!   `DisableThreadLibraryCalls`): these need Windows UI or loader APIs. [`USER_IMAGE_LIST`],
//!   [`ACE_COLUMNS`] and [`InitStep`] record the arguments and order of the native calls.
//! - The `FIXME` and `ERR` traces.
//!
//! The DACL presence bit and pointer are modeled separately by [`Dacl`]: a missing DACL or query
//! failure yields zero masks, while a present null DACL grants all access bits. Wine's C code
//! dereferences a null DACL (`dacl->AceCount`) instead, so the all-bits result follows Windows
//! semantics and is not shown by Wine's source.

/// `ACCESS_ALLOWED_ACE_TYPE` from `include/winnt.h`.
pub const ACCESS_ALLOWED_ACE_TYPE: u8 = 0x0;
/// `ACCESS_DENIED_ACE_TYPE` from `include/winnt.h`.
pub const ACCESS_DENIED_ACE_TYPE: u8 = 0x1;
/// `SI_ACCESS_GENERAL` from `include/aclui.h`.
pub const SI_ACCESS_GENERAL: u32 = 0x0002_0000;
/// `SI_PAGE_TITLE` from `include/aclui.h`.
pub const SI_PAGE_TITLE: u32 = 0x0000_0800;
/// `PSP_DEFAULT` from `include/prsht.h`.
pub const PSP_DEFAULT: u32 = 0x0000_0000;
/// `PSP_USETITLE` from `include/prsht.h`.
pub const PSP_USETITLE: u32 = 0x0000_0008;
/// `PSP_USECALLBACK` from `include/prsht.h`.
pub const PSP_USECALLBACK: u32 = 0x0000_0080;
/// `PSPCB_ADDREF` from `include/prsht.h`.
pub const PSPCB_ADDREF: u32 = 0;
/// `PSPCB_RELEASE` from `include/prsht.h`.
pub const PSPCB_RELEASE: u32 = 1;
/// `PSPCB_CREATE` from `include/prsht.h`.
pub const PSPCB_CREATE: u32 = 2;
/// `PSH_DEFAULT` from `include/prsht.h`.
pub const PSH_DEFAULT: u32 = 0x0000_0000;
/// `LVIS_FOCUSED` from `include/commctrl.h`.
pub const LVIS_FOCUSED: u32 = 0x0000_0001;
/// `LVIS_SELECTED` from `include/commctrl.h`.
pub const LVIS_SELECTED: u32 = 0x0000_0002;
/// `ILC_MASK` from `include/commctrl.h`.
pub const ILC_MASK: u32 = 0x0000_0001;
/// `ILC_COLOR32` from `include/commctrl.h`.
pub const ILC_COLOR32: u32 = 0x0000_0020;

/// `IDD_SECURITY_PROPERTIES` from `dlls/aclui/resource.h`.
pub const IDD_SECURITY_PROPERTIES: u32 = 100;
/// `IDC_USERS` from `dlls/aclui/resource.h`.
pub const IDC_USERS: u32 = 101;
/// `IDC_ACE_USER` from `dlls/aclui/resource.h`.
pub const IDC_ACE_USER: u32 = 110;
/// `IDC_ACE` from `dlls/aclui/resource.h`.
pub const IDC_ACE: u32 = 111;
/// `IDS_PERMISSION_FOR` from `dlls/aclui/resource.h`.
pub const IDS_PERMISSION_FOR: u32 = 1000;
/// `IDB_USER_ICONS` from `dlls/aclui/resource.h`.
pub const IDB_USER_ICONS: u32 = 2000;
/// `IDB_CHECKBOX` from `dlls/aclui/resource.h`.
pub const IDB_CHECKBOX: u32 = 2001;

/// An error returned by one of the security-information callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityCallError {
    message: String,
}

impl SecurityCallError {
    /// Creates a callback error retaining its diagnostic message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Failure stages while `CreateSecurityPage` gathers object information and creates a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecurityPageError {
    ObjectInformation(SecurityCallError),
    PageCreation(SecurityCallError),
    SecurityDescriptor(SecurityCallError),
    AccessRights(SecurityCallError),
}

/// Failure stages reported by the `EditSecurity` wrapper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditSecurityError {
    ObjectInformation(SecurityCallError),
    PageCreation(SecurityPageError),
}

/// Whether an access-entry name is literal text or a resource identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessName<'a> {
    Literal(&'a str),
    ResourceId(u32),
}

/// A deterministic resource-loading failure useful to callers that need a typed error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessNameError {
    ResourceNotFound(u32),
}

/// Reasons passed to `DllMain`, with nonstandard values preserved for completeness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllReason {
    ProcessAttach,
    ProcessDetach,
    ThreadAttach,
    ThreadDetach,
    Other(u32),
}

/// Portable action selected by `DllMain` for a loader notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllMainAction {
    Noop,
    InitializeAndDisableThreadNotifications,
}

/// Models the ordered failure handling of `CreateSecurityPage`.
///
/// Object information is requested before property-page creation; if it fails, the callback
/// is not invoked, just as the native function returns before attempting page creation.
pub fn create_security_page_decision(
    object_information: Result<(), SecurityCallError>,
    page_creation: impl FnOnce() -> Result<(), SecurityCallError>,
) -> Result<(), SecurityPageError> {
    object_information.map_err(SecurityPageError::ObjectInformation)?;
    page_creation().map_err(SecurityPageError::PageCreation)
}

/// Models the ordered callbacks during `security_page_init_dlg`.
pub fn security_page_init_decision(
    security_descriptor: Result<(), SecurityCallError>,
    access_rights: impl FnOnce() -> Result<(), SecurityCallError>,
) -> Result<(), SecurityPageError> {
    security_descriptor.map_err(SecurityPageError::SecurityDescriptor)?;
    access_rights().map_err(SecurityPageError::AccessRights)
}

/// Models the ordered failure handling of `EditSecurity`.
pub fn edit_security_decision(
    object_information: Result<(), SecurityCallError>,
    page_creation: impl FnOnce() -> Result<(), SecurityPageError>,
) -> Result<(), EditSecurityError> {
    object_information.map_err(EditSecurityError::ObjectInformation)?;
    page_creation().map_err(EditSecurityError::PageCreation)
}

/// Returns the property-sheet title flag when `SI_PAGE_TITLE` is set.
pub fn page_title_flags(object_flags: u32) -> u32 {
    if object_flags & SI_PAGE_TITLE != 0 {
        PSP_USETITLE
    } else {
        0
    }
}

/// Resolves a literal access name directly, or loads a resource-backed name.
pub fn resolve_access_name(
    name: AccessName<'_>,
    load_resource: impl FnOnce(u32) -> Result<String, AccessNameError>,
) -> Result<String, AccessNameError> {
    match name {
        AccessName::Literal(text) => Ok(text.to_owned()),
        AccessName::ResourceId(id) => load_resource(id),
    }
}

/// Selects the deterministic action taken by Wine's `DllMain`.
pub fn dll_main_decision(reason: DllReason) -> DllMainAction {
    match reason {
        DllReason::ProcessAttach => DllMainAction::InitializeAndDisableThreadNotifications,
        DllReason::ProcessDetach
        | DllReason::ThreadAttach
        | DllReason::ThreadDetach
        | DllReason::Other(_) => DllMainAction::Noop,
    }
}

/// An ACE, reduced to the fields the C code reads. `sid` is the operand of `EqualSid`, so
/// SID equality is whatever `S: PartialEq` defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ace<S> {
    pub ace_type: u8,
    pub sid: S,
    pub mask: u32,
}

/// The `allowed` and `denied` out-parameters of `compute_access_masks`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessMasks {
    pub allowed: u32,
    pub denied: u32,
}

/// One `SI_ACCESS` entry's mask and flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessEntry {
    pub mask: u32,
    pub flags: u32,
}

/// One `SI_ACCESS` entry together with its literal or resource-backed display name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedAccessEntry<'a> {
    pub access: AccessEntry,
    pub name: AccessName<'a>,
}

/// One access-list row. `true` shows "X" and `false` shows "-".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessRow {
    pub allowed: bool,
    pub denied: bool,
}

/// Builds the displayed names from general access entries, preserving table order.
///
/// As in Wine's `init_access_list`, entries without [`SI_ACCESS_GENERAL`] are skipped. Resource
/// loading is performed only for displayed entries, and a load failure is returned to the caller.
pub fn access_list_rows(
    access: &[NamedAccessEntry<'_>],
    mut load_resource: impl FnMut(u32) -> Result<String, AccessNameError>,
) -> Result<Vec<String>, AccessNameError> {
    access
        .iter()
        .filter(|entry| (entry.access.flags & SI_ACCESS_GENERAL) != 0)
        .map(|entry| resolve_access_name(entry.name, &mut load_resource))
        .collect()
}

/// `get_sid_from_ace`: the SID of an allowed or denied ACE, `None` for any other type.
pub fn sid_from_ace<S>(ace: &Ace<S>) -> Option<&S> {
    match ace.ace_type {
        ACCESS_ALLOWED_ACE_TYPE | ACCESS_DENIED_ACE_TYPE => Some(&ace.sid),
        _ => None,
    }
}

/// Returns the distinct SIDs that `init_users` would offer to `add_user`, in DACL order.
///
/// This models the ACE-type filter and `EqualSid` duplicate check; account-name lookup and
/// list-view insertion are outside the portable logic represented here.
pub fn user_sids<S: PartialEq>(dacl: Option<&[Ace<S>]>) -> Vec<&S> {
    user_sids_from_ace_results(dacl.unwrap_or(&[]).iter().map(Ok::<_, ()>))
}

/// Like [`user_sids`], but models `GetAce` failures while walking a DACL.
///
/// Wine's `init_users` stops at the first failed `GetAce` call, so ACEs after an error are not
/// considered. Errors are otherwise ignored; the caller can retain the platform-specific error.
pub fn user_sids_from_ace_results<'a, S: PartialEq + 'a, E>(
    aces: impl IntoIterator<Item = Result<&'a Ace<S>, E>>,
) -> Vec<&'a S> {
    let mut users = Vec::new();
    for ace in aces {
        let Ok(ace) = ace else {
            break;
        };
        let Some(sid) = sid_from_ace(ace) else {
            continue;
        };
        if !users.contains(&sid) {
            users.push(sid);
        }
    }
    users
}

/// Models the DACL pointer and presence bit returned by `GetSecurityDescriptorDacl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dacl<'a, S> {
    /// The descriptor has no DACL or querying it failed; no ACEs contribute masks.
    Absent,
    /// The descriptor has a DACL pointer, which may be null.
    Present(Option<&'a [Ace<S>]>),
}

/// `compute_access_masks`: ORs the masks of the allowed and denied ACEs that name `sid`.
/// A missing DACL and a failed DACL query yield zero masks. A present null DACL grants all
/// access, represented by all bits in the allowed mask.
pub fn compute_access_masks<S: PartialEq>(dacl: Option<&[Ace<S>]>, sid: &S) -> AccessMasks {
    compute_access_masks_from_ace_results(dacl.unwrap_or(&[]).iter().map(Ok::<_, ()>), sid)
}

/// Computes masks while preserving the DACL presence bit and pointer distinction.
pub fn compute_access_masks_for_dacl<S: PartialEq>(dacl: Dacl<'_, S>, sid: &S) -> AccessMasks {
    match dacl {
        Dacl::Absent => AccessMasks::default(),
        Dacl::Present(None) => AccessMasks {
            allowed: u32::MAX,
            denied: 0,
        },
        Dacl::Present(Some(aces)) => compute_access_masks(Some(aces), sid),
    }
}

/// Like [`compute_access_masks`], but models `GetAce` failures while walking a DACL.
///
/// Wine's `compute_access_masks` stops at the first failed `GetAce` call, retaining masks
/// accumulated from earlier ACEs and ignoring all later ACEs.
pub fn compute_access_masks_from_ace_results<'a, S: PartialEq + 'a, E>(
    aces: impl IntoIterator<Item = Result<&'a Ace<S>, E>>,
    sid: &S,
) -> AccessMasks {
    let mut masks = AccessMasks::default();
    for ace in aces {
        let Ok(ace) = ace else {
            break;
        };
        let Some(ace_sid) = sid_from_ace(ace) else {
            continue;
        };
        if ace_sid != sid {
            continue;
        }
        if ace.ace_type == ACCESS_ALLOWED_ACE_TYPE {
            masks.allowed |= ace.mask;
        } else {
            masks.denied |= ace.mask;
        }
    }
    masks
}

/// The row logic of `update_access_list`: one row per `SI_ACCESS_GENERAL` entry, in table
/// order. A cell is "X" when every bit of the entry's mask is set in the column's mask.
pub fn access_rows(access: &[AccessEntry], masks: AccessMasks) -> Vec<AccessRow> {
    access
        .iter()
        .filter(|entry| (entry.flags & SI_ACCESS_GENERAL) != 0)
        .map(|entry| AccessRow {
            allowed: (entry.mask & masks.allowed) == entry.mask,
            denied: (entry.mask & masks.denied) == entry.mask,
        })
        .collect()
}

/// A GUID with the field layout of `include/guiddef.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_ISecurityInformation`, which `dlls/aclui/aclui.spec` exports, from `include/aclui.h`.
pub const IID_ISECURITY_INFORMATION: Guid = Guid {
    data1: 0x965f_c360,
    data2: 0x16ff,
    data3: 0x11d0,
    data4: [0x91, 0xcb, 0x00, 0xaa, 0x00, 0xbb, 0xb7, 0x23],
};

/// The English `IDS_PERMISSION_FOR` string from `dlls/aclui/aclui.rc`.
pub const PERMISSION_FOR_FORMAT: &str = "Permissions for %1";

/// Substitutes an object or user name into [`PERMISSION_FOR_FORMAT`].
pub fn permission_for_text(name: &str) -> String {
    PERMISSION_FOR_FORMAT.replacen("%1", name, 1)
}

/// The property-sheet flags of `CreateSecurityPage`. `PSP_USECALLBACK` is always set, and
/// `PSP_USETITLE` follows [`page_title_flags`].
pub fn security_page_flags(object_flags: u32) -> u32 {
    PSP_DEFAULT | PSP_USECALLBACK | page_title_flags(object_flags)
}

/// `SID_NAME_USE` from `include/winnt.h`, as returned by `LookupAccountSidW`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidNameUse {
    User,
    Group,
    Domain,
    Alias,
    WellKnownGroup,
    DeletedAccount,
    Invalid,
    Unknown,
    /// A value outside the `SidType*` range, preserved as received.
    Other(u32),
}

impl SidNameUse {
    /// Maps a raw `SID_NAME_USE` value.
    pub fn from_raw(value: u32) -> Self {
        match value {
            1 => Self::User,
            2 => Self::Group,
            3 => Self::Domain,
            4 => Self::Alias,
            5 => Self::WellKnownGroup,
            6 => Self::DeletedAccount,
            7 => Self::Invalid,
            8 => Self::Unknown,
            other => Self::Other(other),
        }
    }

    /// The `iImage` that `add_user` assigns: the group icon (0) for groups, the user icon (1)
    /// otherwise.
    pub fn user_icon_index(self) -> i32 {
        match self {
            Self::Group | Self::WellKnownGroup => 0,
            _ => 1,
        }
    }
}

/// The `LVCFMT_*` alignment of a list column, from `include/commctrl.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnAlignment {
    Left,
    Center,
}

/// A report-view column as inserted by `security_page_init_dlg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListColumn {
    pub alignment: ColumnAlignment,
    pub width: i32,
}

/// The ACE list columns: the permission name, then "Allow" and "Deny".
pub const ACE_COLUMNS: [ListColumn; 3] = [
    ListColumn {
        alignment: ColumnAlignment::Left,
        width: 170,
    },
    ListColumn {
        alignment: ColumnAlignment::Center,
        width: 85,
    },
    ListColumn {
        alignment: ColumnAlignment::Center,
        width: 85,
    },
];

/// The arguments of the `create_image_list` call that builds the user icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageListSpec {
    pub width: u32,
    pub height: u32,
    pub image_count: u32,
    pub flags: u32,
    /// The `COLORREF` treated as transparent, `RGB(255, 0, 255)`.
    pub mask_color: u32,
    pub bitmap_resource: u32,
}

/// The user icon image list created by `security_page_init_dlg`.
pub const USER_IMAGE_LIST: ImageListSpec = ImageListSpec {
    width: 18,
    height: 18,
    image_count: 2,
    flags: ILC_COLOR32 | ILC_MASK,
    mask_color: 0x00ff_00ff,
    bitmap_resource: IDB_USER_ICONS,
};

impl AccessRow {
    /// The Allow-column text: "X" when set, "-" otherwise.
    pub fn allowed_text(self) -> &'static str {
        cell_text(self.allowed)
    }

    /// The Deny-column text: "X" when set, "-" otherwise.
    pub fn denied_text(self) -> &'static str {
        cell_text(self.denied)
    }
}

fn cell_text(set: bool) -> &'static str {
    if set {
        "X"
    } else {
        "-"
    }
}

/// A `WM_NOTIFY` message that `security_page_proc` distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notification {
    /// `LVN_ITEMCHANGED` from `IDC_USERS`, with the old and new `LVIS_*` states.
    UsersListItemChanged { old_state: u32, new_state: u32 },
    /// Any other notification.
    Other,
}

/// How `security_page_proc` answers a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotifyDecision {
    pub handled: bool,
    pub update_access_list: bool,
}

/// Models the `WM_NOTIFY` branch of `security_page_proc`. Only a user that becomes selected
/// refreshes the access list.
pub fn notify_decision(notification: Notification) -> NotifyDecision {
    match notification {
        Notification::UsersListItemChanged {
            old_state,
            new_state,
        } => NotifyDecision {
            handled: true,
            update_access_list: (old_state & LVIS_SELECTED) == 0
                && (new_state & LVIS_SELECTED) != 0,
        },
        Notification::Other => NotifyDecision {
            handled: false,
            update_access_list: false,
        },
    }
}

/// The dialog-initialization steps of `security_page_init_dlg`, in the order Wine runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitStep {
    /// The extended style and the single column of the users list.
    UsersListSetup,
    /// Recorded only when the user image list was created.
    UserImageList,
    PopulateUsers,
    AceListSetup,
    PopulateAccessList,
    SelectFirstUser,
}

/// Models `security_page_init_dlg`. The security descriptor and access rights are fetched first.
/// If the image list cannot be created, the function returns before the users and access rows
/// are populated, and the steps run so far are returned. The first user is selected only when
/// `user_count` reports at least one user.
pub fn security_page_init_plan(
    security_descriptor: Result<(), SecurityCallError>,
    access_rights: impl FnOnce() -> Result<(), SecurityCallError>,
    create_image_list: impl FnOnce() -> bool,
    user_count: impl FnOnce() -> usize,
) -> Result<Vec<InitStep>, SecurityPageError> {
    security_descriptor.map_err(SecurityPageError::SecurityDescriptor)?;
    access_rights().map_err(SecurityPageError::AccessRights)?;

    let mut steps = vec![InitStep::UsersListSetup];
    if !create_image_list() {
        return Ok(steps);
    }
    steps.extend([
        InitStep::UserImageList,
        InitStep::PopulateUsers,
        InitStep::AceListSetup,
        InitStep::PopulateAccessList,
    ]);
    if user_count() > 0 {
        steps.push(InitStep::SelectFirstUser);
    }
    Ok(steps)
}

/// A user offered in the users list, with the icon chosen by `add_user`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageUser<'a, S> {
    pub sid: &'a S,
    pub name: String,
    pub icon_index: i32,
}

/// Models `init_users` with `add_user`. ACEs are walked in DACL order, and an ACE whose SID is
/// already listed is skipped. A SID whose name lookup fails is not recorded, so a later ACE with
/// the same SID is looked up again. The walk stops at the first `GetAce` failure.
pub fn page_users<'a, S: PartialEq, E>(
    aces: impl IntoIterator<Item = Result<&'a Ace<S>, E>>,
    mut lookup_name: impl FnMut(&S) -> Option<(String, SidNameUse)>,
) -> Vec<PageUser<'a, S>> {
    let mut users: Vec<PageUser<'a, S>> = Vec::new();
    for ace in aces {
        let Ok(ace) = ace else {
            break;
        };
        let Some(sid) = sid_from_ace(ace) else {
            continue;
        };
        if users.iter().any(|user| user.sid == sid) {
            continue;
        }
        let Some((name, name_use)) = lookup_name(sid) else {
            continue;
        };
        users.push(PageUser {
            sid,
            name,
            icon_index: name_use.user_icon_index(),
        });
    }
    users
}

/// How `security_page_callback` answers a property-sheet callback message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageCallbackOutcome {
    /// Whether the page state is freed, which happens only for `PSPCB_RELEASE`.
    pub release_page: bool,
    pub result: u32,
}

/// Models `security_page_callback`, which always returns 1.
pub fn security_page_callback_decision(msg: u32) -> PageCallbackOutcome {
    PageCallbackOutcome {
        release_page: msg == PSPCB_RELEASE,
        result: 1,
    }
}

/// Models the reference counting of `CreateSecurityPage`. The reference is taken only after the
/// object information is read, and it is dropped again when the property-sheet page cannot be
/// created.
pub fn create_security_page_with_refs(
    object_information: Result<(), SecurityCallError>,
    add_ref: impl FnOnce(),
    create_page: impl FnOnce() -> Result<(), SecurityCallError>,
    release: impl FnOnce(),
) -> Result<(), SecurityPageError> {
    object_information.map_err(SecurityPageError::ObjectInformation)?;
    add_ref();
    match create_page() {
        Ok(()) => Ok(()),
        Err(error) => {
            release();
            Err(SecurityPageError::PageCreation(error))
        }
    }
}

/// The success test of `EditSecurity`: `PropertySheetW` returns -1 on failure.
pub fn edit_security_result(property_sheet_result: isize) -> bool {
    property_sheet_result != -1
}

/// The `str` buffer size, in WCHARs, of `init_access_list`.
const ACCESS_NAME_BUFFER_UNITS: usize = 256;

/// Models the name handling of `init_access_list`. A failed resource load keeps the row with an
/// empty name, as Wine does. Loaded text is cut to 255 UTF-16 units, the limit `LoadStringW`
/// applies to a 256-unit buffer. Literal names are used unchanged.
pub fn access_list_rows_lenient(
    access: &[NamedAccessEntry<'_>],
    mut load_string: impl FnMut(u32) -> Option<String>,
) -> Vec<String> {
    access
        .iter()
        .filter(|entry| (entry.access.flags & SI_ACCESS_GENERAL) != 0)
        .map(|entry| match entry.name {
            AccessName::Literal(text) => text.to_owned(),
            AccessName::ResourceId(id) => load_string(id)
                .map(|text| truncate_utf16(&text, ACCESS_NAME_BUFFER_UNITS - 1))
                .unwrap_or_default(),
        })
        .collect()
}

fn truncate_utf16(text: &str, max_units: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(max_units).collect();
    String::from_utf16_lossy(&units)
}

/// The page title passed to the property sheet, present only with `SI_PAGE_TITLE`.
pub fn page_title_text(object_flags: u32, title: Option<&str>) -> Option<&str> {
    if object_flags & SI_PAGE_TITLE != 0 {
        title
    } else {
        None
    }
}

/// The `IDD_SECURITY_PROPERTIES` template header in `aclui.rc`.
pub const SECURITY_DIALOG_TEMPLATE_ID: u32 = IDD_SECURITY_PROPERTIES;
pub const SECURITY_DIALOG_CAPTION: &str = "Security";
pub const SECURITY_DIALOG_WIDTH: i32 = 240;
pub const SECURITY_DIALOG_HEIGHT: i32 = 215;
pub const SECURITY_DIALOG_FONT: (u32, &str) = (8, "MS Shell Dlg");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogControlKind {
    Static,
    ListView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A control of `IDD_SECURITY_PROPERTIES`; `id` is `None` for the `-1` label controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogControl {
    pub id: Option<u32>,
    pub kind: DialogControlKind,
    pub rect: DialogRect,
}

/// The controls of `IDD_SECURITY_PROPERTIES` in `aclui.rc`, in template order.
pub const SECURITY_DIALOG_CONTROLS: [DialogControl; 6] = [
    DialogControl {
        id: None,
        kind: DialogControlKind::Static,
        rect: DialogRect {
            x: 5,
            y: 5,
            width: 230,
            height: 10,
        },
    },
    DialogControl {
        id: Some(IDC_USERS),
        kind: DialogControlKind::ListView,
        rect: DialogRect {
            x: 5,
            y: 17,
            width: 230,
            height: 63,
        },
    },
    DialogControl {
        id: Some(IDC_ACE_USER),
        kind: DialogControlKind::Static,
        rect: DialogRect {
            x: 5,
            y: 105,
            width: 110,
            height: 10,
        },
    },
    DialogControl {
        id: None,
        kind: DialogControlKind::Static,
        rect: DialogRect {
            x: 120,
            y: 105,
            width: 55,
            height: 10,
        },
    },
    DialogControl {
        id: None,
        kind: DialogControlKind::Static,
        rect: DialogRect {
            x: 180,
            y: 105,
            width: 55,
            height: 10,
        },
    },
    DialogControl {
        id: Some(IDC_ACE),
        kind: DialogControlKind::ListView,
        rect: DialogRect {
            x: 5,
            y: 115,
            width: 230,
            height: 95,
        },
    },
];

/// One release step of `security_page_free`, in the order Wine performs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeStep {
    UserName(usize),
    UserArray,
    Descriptor,
    ImageList,
    Security,
    Page,
}

pub fn security_page_free_steps(user_count: usize, has_image_list: bool) -> Vec<FreeStep> {
    let mut steps: Vec<FreeStep> = (0..user_count).map(FreeStep::UserName).collect();
    steps.push(FreeStep::UserArray);
    steps.push(FreeStep::Descriptor);
    if has_image_list {
        steps.push(FreeStep::ImageList);
    }
    steps.extend([FreeStep::Security, FreeStep::Page]);
    steps
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod entry_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod page_checks;
