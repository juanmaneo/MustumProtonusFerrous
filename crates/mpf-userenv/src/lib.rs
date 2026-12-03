//! Partial `userenv` profile-path logic based on Wine's
//! `dlls/userenv/userenv_main.c`.
//!
//! Profile-path computation and Wine's profile and policy stubs are modeled. Values that Wine
//! reads from the registry, a token, or the process environment are inputs
//! here, and results are returned as `Vec<u16>` instead of filling caller
//! buffers.
//!
//! Ported behavior:
//!
//! - `CreateEnvironmentBlock`: profile variables only (`USERPROFILE`,
//!   `APPDATA`, `LOCALAPPDATA`), see [`profile_vars`].
//! - `GetProfilesDirectoryW`: buffer rule after expansion, see
//!   [`profiles_directory`].
//! - `GetUserProfileDirectoryW`: `<profiles>\<account>` composition and
//!   sizing, see [`user_profile_directory`].
//!
//! Wide environment expansion uses an explicit environment block; see
//! [`expand_environment_strings_for_user`].
//!
//! Wine's profile, policy, app-container and shortcut stubs are also modeled
//! by the functions re-exported below. These are not operational services.
//!
//! Remaining work:
//!
//! - `CreateEnvironmentBlock` registry, token and environment-merge steps:
//!   need a live registry, token and process environment.
//! - `DestroyEnvironmentBlock`: frees an NT environment block.
//! - `ExpandEnvironmentStringsForUserA`: requires ANSI codepage conversion.
//! - `GetProfilesDirectoryA`: ANSI wrapper over registry access and codepages.
//! - `GetUserProfileDirectoryA`: ANSI wrapper over a token lookup.
//!
//! Deviations from the C:
//!
//! - Registry values are read and expanded by the caller. An empty
//!   `ProfilesDirectory` is treated as no profiles directory, where Wine reads
//!   `profiles_dir[-1]`, which is undefined.
//! - [`user_profile_directory`] returns `Err(0)` for an empty profiles
//!   directory. Wine leaves `*lpcchSize` untouched on that path.
//! - Only the Default-profile length check is modeled. `MAX_PATH` truncation
//!   and other buffer limits are not.

mod expand;
mod stubs;

pub use expand::{expand_environment_strings_for_user, Expansion};

pub use stubs::{
    create_app_container_profile, enter_critical_policy_section, get_all_users_profile_directory,
    get_applied_gpo_list, get_default_user_profile_directory, get_profile_type,
    leave_critical_policy_section, load_user_profile, register_gp_notification,
    unload_user_profile, unregister_gp_notification, userenv_138, UserenvError,
    ERROR_ACCESS_DENIED, E_NOTIMPL, HKEY_CURRENT_USER,
};

/// Folder name of the default user profile.
const DEFAULT_PROFILE: &str = "Default";
const SYSTEM_PROFILE_SUFFIX: &str = r"\system32\config\systemprofile";
const LOCAL_SERVICE_SUFFIX: &str = r"\ServiceProfiles\LocalService";
const NETWORK_SERVICE_SUFFIX: &str = r"\ServiceProfiles\NetworkService";
const APPDATA_ROAMING_SUFFIX: &str = r"\AppData\Roaming";
const APPDATA_LOCAL_SUFFIX: &str = r"\AppData\Local";
/// Size in characters of the `buf` array in `CreateEnvironmentBlock`.
const UNICODE_STRING_MAX_CHARS: usize = 32767;
const BACKSLASH: u16 = b'\\' as u16;

/// Built-in account whose profile lives under the Windows directory.
pub enum ServiceAccount {
    LocalSystem,
    LocalService,
    NetworkService,
}

impl ServiceAccount {
    fn profile_suffix(self) -> &'static str {
        match self {
            Self::LocalSystem => SYSTEM_PROFILE_SUFFIX,
            Self::LocalService => LOCAL_SERVICE_SUFFIX,
            Self::NetworkService => NETWORK_SERVICE_SUFFIX,
        }
    }
}

/// Who the environment block is built for.
pub enum Principal<'a> {
    /// No token: the default user profile.
    Default,
    /// A built-in service account.
    Service(ServiceAccount),
    /// A user, identified by the account name from its token.
    User(&'a [u16]),
}

/// Profile variables set by `CreateEnvironmentBlock`. `None` means Wine
/// does not set that variable.
pub struct ProfileVars {
    pub userprofile: Option<Vec<u16>>,
    pub appdata: Option<Vec<u16>>,
    pub localappdata: Option<Vec<u16>>,
}

/// Computes the profile variables for `principal`. `profiles_dir` is the
/// registry `ProfilesDirectory` value after expansion, and `windows_dir` is
/// the Windows directory. Service accounts ignore `profiles_dir`.
pub fn profile_vars(
    profiles_dir: &[u16],
    windows_dir: &[u16],
    principal: Principal<'_>,
) -> ProfileVars {
    match principal {
        Principal::Default => ProfileVars {
            userprofile: default_profile(&with_trailing_backslash(profiles_dir)),
            appdata: None,
            localappdata: None,
        },
        Principal::Service(account) => {
            let root = join(windows_dir, &wide(account.profile_suffix()));
            ProfileVars {
                appdata: Some(join(&root, &wide(APPDATA_ROAMING_SUFFIX))),
                localappdata: Some(join(&root, &wide(APPDATA_LOCAL_SUFFIX))),
                userprofile: Some(root),
            }
        }
        Principal::User(account) => {
            let userprofile = if profiles_dir.is_empty() {
                None
            } else {
                Some(join(&with_trailing_backslash(profiles_dir), account))
            };
            ProfileVars {
                userprofile,
                appdata: None,
                localappdata: None,
            }
        }
    }
}

/// `GetProfilesDirectoryW` after `ExpandEnvironmentStringsW`. `capacity` is
/// the caller's buffer size in characters, or `None` for a NULL buffer.
/// Returns `Err` with the length Wine stores in `*lpcchSize` when the call
/// fails.
pub fn profiles_directory(expanded: &[u16], capacity: Option<usize>) -> Result<Vec<u16>, usize> {
    match capacity {
        Some(cap) if !expanded.is_empty() && cap >= expanded.len() => Ok(expanded.to_vec()),
        _ => Err(expanded.len()),
    }
}

/// `GetUserProfileDirectoryW` for an account in `profiles_dir`. `capacity`
/// is the caller's buffer size in characters, including the NUL, or `None`
/// for a NULL buffer. Returns `Err` with the required size, including the
/// NUL, when the call fails.
pub fn user_profile_directory(
    profiles_dir: &[u16],
    account: &[u16],
    capacity: Option<usize>,
) -> Result<Vec<u16>, usize> {
    if profiles_dir.is_empty() {
        return Err(0);
    }
    let mut path = profiles_dir.to_vec();
    path.push(BACKSLASH);
    path.extend_from_slice(account);
    let required = path.len() + 1;
    match capacity {
        Some(cap) if cap >= required => Ok(path),
        _ => Err(required),
    }
}

fn default_profile(profiles: &[u16]) -> Option<Vec<u16>> {
    // Mirrors `len * sizeof(WCHAR) + sizeof(L"Default") < sizeof(buf)`: the
    // `+ 1` is the NUL that `sizeof(L"Default")` includes.
    if profiles.is_empty() || profiles.len() + DEFAULT_PROFILE.len() + 1 >= UNICODE_STRING_MAX_CHARS
    {
        None
    } else {
        Some(join(profiles, &wide(DEFAULT_PROFILE)))
    }
}

fn with_trailing_backslash(dir: &[u16]) -> Vec<u16> {
    match dir.last() {
        None => Vec::new(),
        Some(&BACKSLASH) => dir.to_vec(),
        Some(_) => join(dir, &[BACKSLASH]),
    }
}

fn join(head: &[u16], tail: &[u16]) -> Vec<u16> {
    let mut out = head.to_vec();
    out.extend_from_slice(tail);
    out
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
