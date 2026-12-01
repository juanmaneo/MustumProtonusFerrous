use mpf_version::{
    ver_install_file_version_status, FixedFileInfo, VIF_DIFFTYPE, VIF_MISMATCH, VIF_SRCOLD,
};

fn info(version_ms: u32, version_ls: u32, file_type: u32, subtype: u32) -> FixedFileInfo {
    FixedFileInfo {
        file_version_ms: version_ms,
        file_version_ls: version_ls,
        file_type,
        file_subtype: subtype,
        ..FixedFileInfo::default()
    }
}

#[test]
fn version_info_decision_matches_ver_install_file_branches() {
    let current = info(2, 0, 1, 0);
    let older = info(1, u32::MAX, 1, 0);
    let different_type = info(2, 0, 2, 3);

    // VIFF_FORCEINSTALL bypasses even available version info.
    assert_eq!(
        ver_install_file_version_status(true, Some(&current), None),
        0
    );
    assert_eq!(ver_install_file_version_status(true, None, Some(&older)), 0);

    // Wine only enters version comparison when destination info is available.
    assert_eq!(
        ver_install_file_version_status(false, None, Some(&older)),
        0
    );
    assert_eq!(
        ver_install_file_version_status(false, Some(&current), Some(&older)),
        VIF_MISMATCH | VIF_SRCOLD
    );

    // A failed source lookup with readable destination info is treated as old.
    assert_eq!(
        ver_install_file_version_status(false, Some(&current), None),
        VIF_MISMATCH | VIF_SRCOLD
    );

    assert_eq!(
        ver_install_file_version_status(false, Some(&older), Some(&current)),
        0
    );
    assert_eq!(
        ver_install_file_version_status(false, Some(&current), Some(&different_type)),
        VIF_MISMATCH | VIF_DIFFTYPE
    );
}
