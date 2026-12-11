use mpf_ntdll::ntstatus::STATUS_PRIVILEGE_NOT_HELD;
use mpf_ntdll::virtual_memory::{
    AddressSpace, MemoryState, VmError, ALLOCATION_GRANULARITY, MEM_COMMIT, MEM_LARGE_PAGES,
    MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, PAGE_SIZE,
};

const LARGE_PAGE_MINIMUM: u64 = 2 * 1024 * 1024;

#[test]
fn valid_large_page_commits_report_missing_privilege_without_mutation() {
    let mut space = AddressSpace::default();

    for size in [LARGE_PAGE_MINIMUM, LARGE_PAGE_MINIMUM - 1] {
        let error = space
            .allocate(
                0,
                0,
                size,
                MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES,
                PAGE_READWRITE,
            )
            .expect_err("Wine rejects a valid large-page request without the privilege");
        assert_eq!(error, VmError::PrivilegeNotHeld);
        assert_eq!(error.status(), STATUS_PRIVILEGE_NOT_HELD);
        assert_eq!(
            space
                .query_basic(ALLOCATION_GRANULARITY)
                .expect("the query address is below the user-space limit")
                .state,
            MemoryState::Free,
            "a denied large-page request must not create a view"
        );
    }

    let invalid_size = space
        .allocate(
            0,
            0,
            LARGE_PAGE_MINIMUM + 1,
            MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES,
            PAGE_READWRITE,
        )
        .expect_err("Wine rejects an effective size that is not a large-page multiple");
    assert_eq!(invalid_size, VmError::InvalidParameter);

    let missing_commit = space
        .allocate(
            0,
            0,
            LARGE_PAGE_MINIMUM,
            MEM_RESERVE | MEM_LARGE_PAGES,
            PAGE_READWRITE,
        )
        .expect_err("Wine requires MEM_COMMIT for a large-page allocation");
    assert_eq!(missing_commit, VmError::InvalidParameter);

    assert_eq!(
        space
            .query_basic(ALLOCATION_GRANULARITY)
            .expect("the query address is below the user-space limit")
            .state,
        MemoryState::Free,
        "rejected large-page requests must not create a view"
    );

    let allocation = space
        .allocate(0, 0, PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)
        .expect("an ordinary allocation should still succeed");
    assert_eq!(allocation.size, PAGE_SIZE);
    assert_eq!(
        space
            .query_basic(allocation.base)
            .expect("the ordinary allocation should be queryable")
            .state,
        MemoryState::Committed
    );
    assert_eq!(
        space
            .free(allocation.base, 0, MEM_RELEASE)
            .expect("the ordinary allocation should be releasable")
            .size,
        PAGE_SIZE
    );
}
