use mpf_userenv::{
    profile_vars, profiles_directory, user_profile_directory, Principal, ServiceAccount,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

enum Who {
    Default,
    LocalSystem,
    LocalService,
    NetworkService,
    User(&'static str),
}

enum Call {
    Profile {
        profiles: &'static str,
        windir: &'static str,
        who: Who,
    },
    ProfilesDir {
        value: &'static str,
        cap: Option<usize>,
    },
    UserDir {
        profiles: &'static str,
        account: &'static str,
        cap: Option<usize>,
    },
}

/// `(ret, size, text)`. `ret` is TRUE for `Ok`. For `Ok`, `size` is what
/// Wine stores in `*lpcchSize`, and `text` is the buffer contents. The
/// environment-block row has no size output, so it uses 0 and carries the
/// three profile variables in `text`.
type Out = (bool, usize, [Option<String>; 3]);
type Want = (bool, usize, [Option<&'static str>; 3]);

struct Vector {
    name: &'static str,
    call: Call,
    want: Want,
}

const WINDIR: &str = r"C:\Windows";
const SYSTEM_ROOT: &str = r"C:\Windows\system32\config\systemprofile";
const LOCAL_SERVICE_ROOT: &str = r"C:\Windows\ServiceProfiles\LocalService";
const NETWORK_SERVICE_ROOT: &str = r"C:\Windows\ServiceProfiles\NetworkService";

// Vectors from the Wine oracle (`target/canon/userenv/oracle.txt`). The
// inputs come from `scenarios.txt`; the expectations are the oracle output.
const VECTORS: &[Vector] = &[
    Vector {
        name: "default_plain",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [Some(r"C:\Users\Default"), None, None]),
    },
    Vector {
        name: "default_trailing_sep",
        call: Call::Profile {
            profiles: r"C:\Users\",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [Some(r"C:\Users\Default"), None, None]),
    },
    Vector {
        name: "default_drive_only",
        call: Call::Profile {
            profiles: "C:",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [Some(r"C:\Default"), None, None]),
    },
    Vector {
        name: "default_root",
        call: Call::Profile {
            profiles: r"\",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [Some(r"\Default"), None, None]),
    },
    Vector {
        name: "default_other_drive_spaces",
        call: Call::Profile {
            profiles: r"D:\Profiles Dir",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [Some(r"D:\Profiles Dir\Default"), None, None]),
    },
    Vector {
        name: "default_missing_profiles",
        call: Call::Profile {
            profiles: "",
            windir: WINDIR,
            who: Who::Default,
        },
        want: (true, 0, [None, None, None]),
    },
    Vector {
        name: "system_basic",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::LocalSystem,
        },
        want: (
            true,
            0,
            [
                Some(SYSTEM_ROOT),
                Some(r"C:\Windows\system32\config\systemprofile\AppData\Roaming"),
                Some(r"C:\Windows\system32\config\systemprofile\AppData\Local"),
            ],
        ),
    },
    Vector {
        name: "system_windir_trailing_sep",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: r"C:\Windows\",
            who: Who::LocalSystem,
        },
        want: (
            true,
            0,
            [
                Some(r"C:\Windows\\system32\config\systemprofile"),
                Some(r"C:\Windows\\system32\config\systemprofile\AppData\Roaming"),
                Some(r"C:\Windows\\system32\config\systemprofile\AppData\Local"),
            ],
        ),
    },
    Vector {
        name: "localservice",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::LocalService,
        },
        want: (
            true,
            0,
            [
                Some(LOCAL_SERVICE_ROOT),
                Some(r"C:\Windows\ServiceProfiles\LocalService\AppData\Roaming"),
                Some(r"C:\Windows\ServiceProfiles\LocalService\AppData\Local"),
            ],
        ),
    },
    Vector {
        name: "networkservice",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::NetworkService,
        },
        want: (
            true,
            0,
            [
                Some(NETWORK_SERVICE_ROOT),
                Some(r"C:\Windows\ServiceProfiles\NetworkService\AppData\Roaming"),
                Some(r"C:\Windows\ServiceProfiles\NetworkService\AppData\Local"),
            ],
        ),
    },
    Vector {
        name: "service_ignores_profiles",
        call: Call::Profile {
            profiles: r"D:\Profiles",
            windir: WINDIR,
            who: Who::LocalSystem,
        },
        want: (
            true,
            0,
            [
                Some(SYSTEM_ROOT),
                Some(r"C:\Windows\system32\config\systemprofile\AppData\Roaming"),
                Some(r"C:\Windows\system32\config\systemprofile\AppData\Local"),
            ],
        ),
    },
    Vector {
        name: "user_basic",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::User("zed"),
        },
        want: (true, 0, [Some(r"C:\Users\zed"), None, None]),
    },
    Vector {
        name: "user_trailing_sep",
        call: Call::Profile {
            profiles: r"C:\Users\",
            windir: WINDIR,
            who: Who::User("zed"),
        },
        want: (true, 0, [Some(r"C:\Users\zed"), None, None]),
    },
    Vector {
        name: "user_missing_profiles",
        call: Call::Profile {
            profiles: "",
            windir: WINDIR,
            who: Who::User("zed"),
        },
        want: (true, 0, [None, None, None]),
    },
    Vector {
        name: "user_account_with_space",
        call: Call::Profile {
            profiles: r"C:\Users",
            windir: WINDIR,
            who: Who::User("John Doe"),
        },
        want: (true, 0, [Some(r"C:\Users\John Doe"), None, None]),
    },
    Vector {
        name: "gpd_exact",
        call: Call::ProfilesDir {
            value: r"C:\Users",
            cap: Some(8),
        },
        want: (true, 8, [Some(r"C:\Users"), None, None]),
    },
    Vector {
        name: "gpd_short",
        call: Call::ProfilesDir {
            value: r"C:\Users",
            cap: Some(7),
        },
        want: (false, 8, [None, None, None]),
    },
    Vector {
        name: "gpd_null_buffer",
        call: Call::ProfilesDir {
            value: r"C:\Users",
            cap: None,
        },
        want: (false, 8, [None, None, None]),
    },
    Vector {
        name: "gpd_empty_value",
        call: Call::ProfilesDir {
            value: "",
            cap: Some(0),
        },
        want: (false, 0, [None, None, None]),
    },
    Vector {
        name: "gup_exact",
        call: Call::UserDir {
            profiles: r"C:\Users",
            account: "zed",
            cap: Some(13),
        },
        want: (true, 13, [Some(r"C:\Users\zed"), None, None]),
    },
    Vector {
        name: "gup_short",
        call: Call::UserDir {
            profiles: r"C:\Users",
            account: "zed",
            cap: Some(12),
        },
        want: (false, 13, [None, None, None]),
    },
    Vector {
        name: "gup_null_buffer",
        call: Call::UserDir {
            profiles: r"C:\Users",
            account: "zed",
            cap: None,
        },
        want: (false, 13, [None, None, None]),
    },
    Vector {
        name: "gup_trailing_sep",
        call: Call::UserDir {
            profiles: r"C:\Users\",
            account: "zed",
            cap: Some(14),
        },
        want: (true, 14, [Some(r"C:\Users\\zed"), None, None]),
    },
    Vector {
        name: "gup_empty_value",
        call: Call::UserDir {
            profiles: "",
            account: "zed",
            cap: Some(0),
        },
        want: (false, 0, [None, None, None]),
    },
];

fn text(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

fn opt(v: &Option<Vec<u16>>) -> Option<String> {
    v.as_deref().map(text)
}

fn observe(call: &Call) -> Out {
    match call {
        Call::Profile {
            profiles,
            windir,
            who,
        } => {
            let user = match who {
                Who::User(name) => wide(name),
                _ => Vec::new(),
            };
            let principal = match who {
                Who::Default => Principal::Default,
                Who::LocalSystem => Principal::Service(ServiceAccount::LocalSystem),
                Who::LocalService => Principal::Service(ServiceAccount::LocalService),
                Who::NetworkService => Principal::Service(ServiceAccount::NetworkService),
                Who::User(_) => Principal::User(&user),
            };
            let vars = profile_vars(&wide(profiles), &wide(windir), principal);
            (
                true,
                0,
                [
                    opt(&vars.userprofile),
                    opt(&vars.appdata),
                    opt(&vars.localappdata),
                ],
            )
        }
        Call::ProfilesDir { value, cap } => match profiles_directory(&wide(value), *cap) {
            Ok(v) => (true, v.len(), [Some(text(&v)), None, None]),
            Err(n) => (false, n, [None, None, None]),
        },
        Call::UserDir {
            profiles,
            account,
            cap,
        } => match user_profile_directory(&wide(profiles), &wide(account), *cap) {
            Ok(v) => (true, v.len() + 1, [Some(text(&v)), None, None]),
            Err(n) => (false, n, [None, None, None]),
        },
    }
}

#[test]
fn matches_wine_oracle_vectors() {
    assert_eq!(VECTORS.len(), 24);
    for v in VECTORS {
        let want = (v.want.0, v.want.1, v.want.2.map(|t| t.map(String::from)));
        assert_eq!(observe(&v.call), want, "{}", v.name);
    }
}

#[test]
fn profile_directory_sizes_count_utf16_code_units() {
    let profiles = wide("C:\\😀");
    let account = wide("👤");
    let path = wide("C:\\😀\\👤");

    assert_eq!(profiles_directory(&profiles, None), Err(5));
    assert_eq!(profiles_directory(&profiles, Some(4)), Err(5));
    assert_eq!(profiles_directory(&profiles, Some(5)), Ok(profiles.clone()));

    assert_eq!(user_profile_directory(&profiles, &account, None), Err(9));
    assert_eq!(user_profile_directory(&profiles, &account, Some(8)), Err(9));
    assert_eq!(
        user_profile_directory(&profiles, &account, Some(9)),
        Ok(path.clone())
    );
    assert_eq!(
        profile_vars(&profiles, &[], Principal::User(&account)).userprofile,
        Some(path)
    );
}

#[test]
fn default_profile_respects_buffer_limit() {
    let fits = vec![u16::from(b'C'); 32757];
    let vars = profile_vars(&fits, &[], Principal::Default);
    assert_eq!(vars.userprofile.as_ref().map(Vec::len), Some(32765));

    let too_long = vec![u16::from(b'C'); 32758];
    let vars = profile_vars(&too_long, &[], Principal::Default);
    assert_eq!(vars.userprofile, None);
}
