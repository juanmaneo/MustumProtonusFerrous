//! Source-derived cases for Wine 11.22 `RtlGetVersion`.

use mpf_ntdll::ntstatus::STATUS_SUCCESS;
use mpf_ntdll::version::{
    rtl_get_version, OsVersionInfoEx, RtlGetVersionData, RtlOsVersionInfo,
    RTL_OSVERSIONINFOEXW_SIZE, RTL_OSVERSIONINFOW_SIZE,
};

fn current_version() -> RtlGetVersionData {
    let mut csd_version = [0; 128];
    for (destination, source) in csd_version.iter_mut().zip("Service Pack 1".encode_utf16()) {
        *destination = source;
    }
    RtlGetVersionData {
        version: OsVersionInfoEx {
            major: 6,
            minor: 1,
            build: 7601,
            platform_id: 2,
            service_pack_major: 1,
            service_pack_minor: 0,
            suite_mask: 0x100,
            product_type: 1,
        },
        csd_version,
    }
}

#[test]
fn native_structure_sizes_match_winternl() {
    assert_eq!(RTL_OSVERSIONINFOW_SIZE, 276);
    assert_eq!(RTL_OSVERSIONINFOEXW_SIZE, 284);
}

#[test]
fn reports_base_and_extended_fields_for_exact_extended_size() {
    let current = current_version();
    let copied_csd_length = "Service Pack 1".encode_utf16().count() + 1;
    let mut output = RtlOsVersionInfo {
        size: RTL_OSVERSIONINFOEXW_SIZE,
        csd_version: [0xffff; 128],
        reserved: 0x5a,
        ..RtlOsVersionInfo::default()
    };

    assert_eq!(rtl_get_version(&current, &mut output), STATUS_SUCCESS);
    assert_eq!(output.size, RTL_OSVERSIONINFOEXW_SIZE);
    assert_eq!((output.major, output.minor, output.build), (6, 1, 7601));
    assert_eq!(output.platform_id, 2);
    assert_eq!(
        &output.csd_version[..copied_csd_length],
        &current.csd_version[..copied_csd_length]
    );
    assert!(output.csd_version[copied_csd_length..]
        .iter()
        .all(|&unit| unit == 0xffff));
    assert_eq!(
        (
            output.service_pack_major,
            output.service_pack_minor,
            output.suite_mask,
            output.product_type,
        ),
        (1, 0, 0x100, 1)
    );
    assert_eq!(output.reserved, 0x5a, "Wine leaves the reserved byte alone");
}

#[test]
fn extended_fields_are_written_only_for_exact_extended_size() {
    let current = current_version();

    let copied_csd_length = "Service Pack 1".encode_utf16().count() + 1;
    for size in [
        0,
        RTL_OSVERSIONINFOW_SIZE,
        RTL_OSVERSIONINFOEXW_SIZE - 1,
        RTL_OSVERSIONINFOEXW_SIZE + 1,
    ] {
        let mut output = RtlOsVersionInfo {
            size,
            csd_version: [0xffff; 128],
            service_pack_major: 0xa1a1,
            service_pack_minor: 0xb2b2,
            suite_mask: 0xc3c3,
            product_type: 0xd4,
            reserved: 0xe5,
            ..RtlOsVersionInfo::default()
        };

        assert_eq!(rtl_get_version(&current, &mut output), STATUS_SUCCESS);
        assert_eq!(output.size, size, "the caller's size field is preserved");
        assert_eq!((output.major, output.minor, output.build), (6, 1, 7601));
        assert_eq!(output.platform_id, 2);
        assert_eq!(
            &output.csd_version[..copied_csd_length],
            &current.csd_version[..copied_csd_length]
        );
        assert!(output.csd_version[copied_csd_length..]
            .iter()
            .all(|&unit| unit == 0xffff));
        assert_eq!(
            (
                output.service_pack_major,
                output.service_pack_minor,
                output.suite_mask,
                output.product_type,
                output.reserved,
            ),
            (0xa1a1, 0xb2b2, 0xc3c3, 0xd4, 0xe5),
            "non-exact sizes do not enable extended-field writes"
        );
    }
}
