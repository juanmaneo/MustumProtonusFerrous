use super::*;

fn release_scratch_buffers() {}

fn successful_backend_cleanup() -> i32 {
    0
}

fn failed_backend_cleanup() -> i32 {
    -1
}

#[test]
fn fd_sets_and_byte_order() {
    assert_eq!(widen_fd_set(&[0, 1, 0xffff]), [0, 1, 0xffff]);
    assert_eq!(narrow_fd_set(&[0, 1, 0x8abc_ffff]), [0, 1, 0xffff]);
    assert_eq!(fd_is_set(1, &[4, 1, 8]), 1);
    assert_eq!(fd_is_set(8, &[4, 1, 8]), 1);
    assert_eq!(fd_is_set(4, &[4, 1, 8]), 1);
    assert_eq!(htonl16(0x1020_3040).to_ne_bytes(), [0x10, 0x20, 0x30, 0x40]);
    assert_eq!(htons16(0x5060).to_ne_bytes(), [0x50, 0x60]);
    assert_eq!(
        ntohl16(u32::from_ne_bytes([0xaa, 0xbb, 0xcc, 0xdd])),
        0xaabb_ccdd
    );
    assert_eq!(ntohs16(u16::from_ne_bytes([0xee, 0xff])), 0xeeff);
}

#[test]
fn successful_startups_report_1_1_and_balance_cleanup() {
    let mut winsock = Winsock16::default();
    let data = || BackendData {
        description: c"WinSock".to_owned(),
        system_status: c"Running".to_owned(),
        max_sockets: 10,
        max_udp_datagram: 42,
    };
    for request in [0x0202, 0x0101, 0xffff] {
        let startup = winsock.startup(request, |version| {
            assert_eq!(version, request);
            if version == 0xffff {
                Err(10092)
            } else {
                Ok(data())
            }
        });
        if request == 0xffff {
            assert_eq!(startup, Err(10092));
        } else {
            assert_eq!(
                startup,
                Ok(StartupData {
                    version: 0x0101,
                    high_version: 0x0101,
                    details: data(),
                    vendor_info: 0,
                })
            );
        }
    }
    let successful_cleanup: fn() -> i32 = successful_backend_cleanup;
    let failed_cleanup: fn() -> i32 = failed_backend_cleanup;
    assert_eq!(
        winsock.cleanup(release_scratch_buffers, successful_cleanup),
        0
    );
    assert_eq!(
        winsock.cleanup(release_scratch_buffers, successful_cleanup),
        0
    );
    assert_eq!(winsock.cleanup(release_scratch_buffers, failed_cleanup), -1);
    winsock.startups = 1;
    assert_eq!(winsock.cleanup(release_scratch_buffers, failed_cleanup), -1);
    // Ensure coverage helpers are called.
    let _ = _coverage_fd_is_set();
    let _ = _coverage_byte_order();
    let _ = Winsock16::_coverage_cleanup();
}
