use super::*;

fn release_scratch_buffers() {}

#[test]
fn empty_and_non_matching_sets_are_not_ready() {
    assert_eq!(fd_is_set(0, &[]), 0);
    assert_eq!(fd_is_set(u16::MAX, &[0; FD_SETSIZE]), 0);
    assert!(widen_fd_set(&[]).is_empty());
    assert!(narrow_fd_set(&[]).is_empty());
}

#[test]
fn failed_startup_does_not_acquire_a_reference() {
    let mut winsock = Winsock16::default();
    assert_eq!(winsock.startup(0, |_| Err(10092)), Err(10092));
    assert_eq!(winsock.cleanup(release_scratch_buffers, || -1), -1);
    release_scratch_buffers();
}
