/// `enum install_res` in `addons.c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallRes {
    Ok = 0,
    Failed = 1,
    Next = 2,
}

const ERROR_SUCCESS: u32 = 0;
const ERROR_PRODUCT_VERSION: u32 = 1638;
/// `ERROR_FILE_NOT_FOUND` from `RegGetValueW`.
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
/// `REG_SZ` and `REG_EXPAND_SZ`, the registered package-directory types accepted by Wine.
pub const REG_EXPAND_SZ: u32 = 2;

/// `install_file`. `first` is the `MsiInstallProductW` result. ERROR_PRODUCT_VERSION makes the C
/// code call again with the reinstall properties, which `retry` stands for, and only that second
/// result is checked.
pub fn install_file_result(first: u32, retry: impl FnOnce() -> u32) -> InstallRes {
    let res = if first == ERROR_PRODUCT_VERSION {
        retry()
    } else {
        first
    };
    if res == ERROR_SUCCESS {
        InstallRes::Ok
    } else {
        InstallRes::Failed
    }
}

/// Properties passed on the `ERROR_PRODUCT_VERSION` retry.
pub const REINSTALL_PROPERTIES: &str = "REINSTALL=ALL REINSTALLMODE=vomus";

/// `install_file`, with the native MSI call supplied by the host.
/// Callback strings exclude the terminating NUL.
pub fn install_file(
    file_name: &[u16],
    mut msi: impl FnMut(&[u16], Option<&str>) -> u32,
) -> InstallRes {
    let file_name = crate::c_str(file_name);
    let first = msi(file_name, None);
    install_file_result(first, || msi(file_name, Some(REINSTALL_PROPERTIES)))
}

/// `install_from_file` control flow. The host canonicalizes with long paths enabled,
/// then opens the file and obtains its final DOS path (without a terminating NUL).
/// Either operation failing permits the search to continue. Allocation failures and
/// the native final-path buffer resize loop are not modeled.
pub fn install_from_file(
    dir: &[u16],
    subdir: &[u16],
    file_name: &[u16],
    canonicalize: impl FnOnce(&[u16]) -> Option<Vec<u16>>,
    final_path_of_open: impl FnOnce(&[u16]) -> Option<Vec<u16>>,
    msi: impl FnMut(&[u16], Option<&str>) -> u32,
) -> InstallRes {
    let path = crate::build_install_path(dir, subdir, file_name);
    let Some(canonical) = canonicalize(&path) else {
        return InstallRes::Next;
    };
    let Some(final_path) = final_path_of_open(crate::c_str(&canonical)) else {
        return InstallRes::Next;
    };
    let Some(target) = install_target(crate::c_str(&final_path)) else {
        return InstallRes::Next;
    };
    install_file(target, msi)
}

/// `install_from_cache`: delete an unverifiable copy and continue searching;
/// otherwise install it, including the product-version retry. Delete errors are ignored.
pub fn install_from_cache(
    cache_file: Option<&[u16]>,
    sha_check: impl FnOnce(&[u16]) -> bool,
    delete: impl FnOnce(&[u16]),
    msi: impl FnMut(&[u16], Option<&str>) -> u32,
) -> InstallRes {
    let Some(file) = cache_file.map(crate::c_str) else {
        return InstallRes::Next;
    };
    if !sha_check(file) {
        delete(file);
        return InstallRes::Next;
    }
    install_file(file, msi)
}

/// The end of `install_from_file`. `final_path` is the path from `GetFinalPathNameByHandleW`.
/// A path of 6 WCHARs or fewer gives `None`, which is `INSTALL_NEXT`. Otherwise a `\\?\` prefix in
/// front of a drive letter is removed, and the result is what gets installed.
pub fn install_target(final_path: &[u16]) -> Option<&[u16]> {
    if final_path.len() <= 6 {
        return None;
    }
    Some(if final_path[5] == u16::from(b':') {
        &final_path[4..]
    } else {
        final_path
    })
}

/// The registered package-directory check in `install_from_registered_dir`. A missing registry
/// value allows the search to continue; any other query error or unsupported type is a failure.
/// Once a supported value is found, `install` determines whether its file check succeeds, fails,
/// or asks the caller to continue to the default directories.
pub fn registered_dir_result<F>(query_result: u32, value_type: u32, install: F) -> InstallRes
where
    F: FnOnce() -> InstallRes,
{
    if query_result == ERROR_FILE_NOT_FOUND {
        return InstallRes::Next;
    }
    if query_result != ERROR_SUCCESS || (value_type != crate::REG_SZ && value_type != REG_EXPAND_SZ)
    {
        return InstallRes::Failed;
    }
    install()
}

/// The search of `install_from_default_dir`. `install` runs on each directory in order, and the
/// first result other than `Next` ends the search. When every directory gives `Next`, so does the
/// search.
pub fn search_dirs<F>(dirs: &[Vec<u16>], mut install: F) -> InstallRes
where
    F: FnMut(&[u16]) -> InstallRes,
{
    for dir in dirs {
        let res = install(dir.as_slice());
        if res != InstallRes::Next {
            return res;
        }
    }
    InstallRes::Next
}

/// The source chain of `install_addon`. The sources run in order and the chain stops at the first
/// result other than `Next`. `None` means every source gave `Next`, so the URL download runs.
pub fn first_settled<I, F>(sources: I) -> Option<InstallRes>
where
    I: IntoIterator<Item = F>,
    F: FnOnce() -> InstallRes,
{
    sources
        .into_iter()
        .map(|source| source())
        .find(|res| *res != InstallRes::Next)
}
