//! Edge-case tests for the ported aclui logic.
//!
//! These cover boundary values and the branches of the three ported functions. Expectations
//! that the oracle run does not produce are marked "Not oracle-derived" in a comment.

use super::*;

#[test]
fn security_page_failure_branches_are_typed_and_ordered() {
    assert_eq!(
        create_security_page_decision(Err(SecurityCallError::new("object info")), || {
            panic!("page creation must not run")
        }),
        Err(SecurityPageError::ObjectInformation(
            SecurityCallError::new("object info")
        ))
    );
    assert_eq!(
        create_security_page_decision(Ok(()), || { Err(SecurityCallError::new("page create")) }),
        Err(SecurityPageError::PageCreation(SecurityCallError::new(
            "page create"
        )))
    );
    assert_eq!(
        edit_security_decision(Err(SecurityCallError::new("object info")), || {
            panic!("page creation must not run")
        }),
        Err(EditSecurityError::ObjectInformation(
            SecurityCallError::new("object info")
        ))
    );
    assert_eq!(
        edit_security_decision(Ok(()), || {
            Err(SecurityPageError::AccessRights(SecurityCallError::new(
                "rights",
            )))
        }),
        Err(EditSecurityError::PageCreation(
            SecurityPageError::AccessRights(SecurityCallError::new("rights"))
        ))
    );
    assert_eq!(edit_security_decision(Ok(()), || Ok(())), Ok(()));
}

#[test]
fn security_page_init_and_title_flags_follow_wine_branches() {
    assert_eq!(
        security_page_init_decision(Err(SecurityCallError::new("security")), || {
            panic!("access-rights callback must not run")
        }),
        Err(SecurityPageError::SecurityDescriptor(
            SecurityCallError::new("security")
        ))
    );
    assert_eq!(
        security_page_init_decision(Ok(()), || Err(SecurityCallError::new("rights"))),
        Err(SecurityPageError::AccessRights(SecurityCallError::new(
            "rights"
        )))
    );
    assert_eq!(security_page_init_decision(Ok(()), || Ok(())), Ok(()));
    assert_eq!(page_title_flags(0), 0);
    assert_eq!(page_title_flags(SI_PAGE_TITLE), PSP_USETITLE);
    assert_eq!(page_title_flags(SI_PAGE_TITLE | 1), PSP_USETITLE);
}

#[test]
fn access_entry_names_distinguish_resource_ids_from_literal_text() {
    assert_eq!(
        resolve_access_name(AccessName::ResourceId(42), |id| Ok(format!(
            "resource-{id}"
        ))),
        Ok("resource-42".to_owned())
    );
    assert_eq!(
        resolve_access_name(AccessName::Literal("Read"), |_| panic!(
            "literal must not load"
        )),
        Ok("Read".to_owned())
    );
    assert_eq!(
        resolve_access_name(AccessName::ResourceId(42), |_| Err(
            AccessNameError::ResourceNotFound(42)
        )),
        Err(AccessNameError::ResourceNotFound(42))
    );
}

#[test]
fn dllmain_only_initializes_for_process_attach() {
    for reason in [
        DllReason::ProcessDetach,
        DllReason::ThreadAttach,
        DllReason::ThreadDetach,
        DllReason::Other(99),
    ] {
        assert_eq!(dll_main_decision(reason), DllMainAction::Noop);
    }
    assert_eq!(
        dll_main_decision(DllReason::ProcessAttach),
        DllMainAction::InitializeAndDisableThreadNotifications
    );
}

fn ace(ace_type: u8, sid: u32, mask: u32) -> Ace<u32> {
    Ace {
        ace_type,
        sid,
        mask,
    }
}

fn acc(mask: u32, flags: u32) -> AccessEntry {
    AccessEntry { mask, flags }
}

#[test]
fn sid_from_ace_only_allowed_and_denied_carry_a_sid() {
    // Not oracle-derived: the oracle run covers types 0x0, 0x1, 0x2 and 0x7f. These types
    // reach the `default:` branch of get_sid_from_ace.
    for ace_type in [0x2, 0x3, 0x5, 0x6, 0x7f, 0x80, 0xff] {
        assert_eq!(
            sid_from_ace(&ace(ace_type, 7, 0)),
            None,
            "ace_type {ace_type:#x}"
        );
    }
}

#[test]
fn sid_from_ace_keeps_sid_identity_at_boundaries() {
    // Not oracle-derived: boundary SID values (0, 1 and u32::MAX).
    for sid in [0, 1, u32::MAX] {
        assert_eq!(
            sid_from_ace(&ace(ACCESS_ALLOWED_ACE_TYPE, sid, 0)),
            Some(&sid)
        );
        assert_eq!(
            sid_from_ace(&ace(ACCESS_DENIED_ACE_TYPE, sid, u32::MAX)),
            Some(&sid)
        );
    }
}

#[test]
fn user_sids_are_unique_and_keep_first_dacl_order() {
    // Derived from Wine's init_users/add_user: only allowed/denied ACEs contribute, and EqualSid
    // prevents inserting the same SID more than once.
    let dacl = [
        ace(ACCESS_ALLOWED_ACE_TYPE, 9, 0),
        ace(ACCESS_DENIED_ACE_TYPE, 2, 0),
        ace(0x5, 7, 0),
        ace(ACCESS_ALLOWED_ACE_TYPE, 9, 1),
        ace(ACCESS_DENIED_ACE_TYPE, 9, 2),
        ace(ACCESS_ALLOWED_ACE_TYPE, 4, 0),
    ];
    assert_eq!(user_sids(Some(&dacl)), vec![&9, &2, &4]);
}

#[test]
fn user_sids_are_empty_without_a_dacl_or_aces() {
    assert!(user_sids::<u32>(None).is_empty());
    assert!(user_sids::<u32>(Some(&[])).is_empty());
}

#[test]
fn dacl_walk_stops_at_the_first_ace_read_error() {
    let dacl = [
        ace(ACCESS_ALLOWED_ACE_TYPE, 1, 0x1),
        ace(ACCESS_DENIED_ACE_TYPE, 2, 0x2),
        ace(ACCESS_ALLOWED_ACE_TYPE, 3, 0x4),
    ];

    assert_eq!(
        user_sids_from_ace_results([Ok(&dacl[0]), Ok(&dacl[1]), Err(()), Ok(&dacl[2])]),
        vec![&1, &2]
    );
    assert_eq!(
        compute_access_masks_from_ace_results(
            [Ok(&dacl[0]), Ok(&dacl[1]), Err(()), Ok(&dacl[2])],
            &3
        ),
        AccessMasks::default()
    );
    assert_eq!(
        compute_access_masks_from_ace_results(
            [Ok(&dacl[0]), Ok(&dacl[1]), Err(()), Ok(&dacl[2])],
            &1
        ),
        AccessMasks {
            allowed: 0x1,
            denied: 0,
        }
    );
}

#[test]
fn compute_without_dacl_is_zero_for_any_sid() {
    // Not oracle-derived: the oracle run queries only SID 1 with a missing DACL.
    for sid in [0, u32::MAX] {
        assert_eq!(compute_access_masks(None, &sid), AccessMasks::default());
        assert_eq!(
            compute_access_masks(Some(&[]), &sid),
            AccessMasks::default()
        );
        assert_eq!(
            compute_access_masks_for_dacl(Dacl::Absent, &sid),
            AccessMasks::default()
        );
    }
}

#[test]
fn present_null_dacl_grants_every_access_bit() {
    let dacl = Dacl::<u32>::Present(None);
    let masks = compute_access_masks_for_dacl(dacl, &42);
    assert_eq!(
        masks,
        AccessMasks {
            allowed: u32::MAX,
            denied: 0,
        }
    );
    assert_eq!(
        access_rows(
            &[
                acc(0, SI_ACCESS_GENERAL),
                acc(1, SI_ACCESS_GENERAL),
                acc(u32::MAX, SI_ACCESS_GENERAL)
            ],
            masks,
        ),
        vec![
            AccessRow {
                allowed: true,
                denied: true,
            },
            AccessRow {
                allowed: true,
                denied: false,
            },
            AccessRow {
                allowed: true,
                denied: false,
            },
        ]
    );
}

#[test]
fn present_non_null_dacl_uses_its_ace_masks() {
    let dacl = [ace(ACCESS_DENIED_ACE_TYPE, 42, 0x4)];
    assert_eq!(
        compute_access_masks_for_dacl(Dacl::Present(Some(&dacl)), &42),
        AccessMasks {
            allowed: 0,
            denied: 0x4,
        }
    );
}

#[test]
fn compute_ors_full_width_masks() {
    // Not oracle-derived: 32-bit boundary masks. Bit 31 and the low 31 bits each come from
    // their own ACE, so the OR must keep every bit.
    let dacl = [
        ace(ACCESS_ALLOWED_ACE_TYPE, 5, 0x8000_0000),
        ace(ACCESS_ALLOWED_ACE_TYPE, 5, 0x7fff_ffff),
        ace(ACCESS_DENIED_ACE_TYPE, 5, 0x8000_0000),
        ace(ACCESS_DENIED_ACE_TYPE, 5, 0x7fff_ffff),
    ];
    assert_eq!(
        compute_access_masks(Some(&dacl), &5),
        AccessMasks {
            allowed: u32::MAX,
            denied: u32::MAX,
        }
    );
}

#[test]
fn access_rows_general_bit_is_the_only_filter() {
    // Not oracle-derived: flag boundaries. SI_ACCESS_GENERAL - 1 is the bit just below the
    // general bit, so it is excluded. The general bit alone, with other bits set, and
    // u32::MAX are included.
    let access = [
        acc(1, 0),
        acc(1, SI_ACCESS_GENERAL - 1),
        acc(1, SI_ACCESS_GENERAL),
        acc(1, SI_ACCESS_GENERAL | 0x1_0000),
        acc(1, u32::MAX),
    ];
    let masks = AccessMasks {
        allowed: 1,
        denied: 0,
    };
    assert_eq!(
        access_rows(&access, masks),
        vec![
            AccessRow {
                allowed: true,
                denied: false,
            };
            3
        ]
    );
}

#[test]
fn access_rows_empty_when_no_entry_is_general() {
    // Not oracle-derived: every entry is filtered out, so the listview gets no rows.
    let access = [acc(0x1, 0x1_0000), acc(0x2, 0x4_0000)];
    let masks = AccessMasks {
        allowed: u32::MAX,
        denied: u32::MAX,
    };
    assert!(access_rows(&access, masks).is_empty());
}

#[test]
fn access_rows_need_every_bit_of_the_mask() {
    // Not oracle-derived: one missing bit at the top of the mask shows "-". The oracle
    // run's masks all fit in 8 bits.
    let access = [acc(0x8000_0001, SI_ACCESS_GENERAL)];
    let masks = AccessMasks {
        allowed: 0x8000_0000,
        denied: u32::MAX,
    };
    assert_eq!(
        access_rows(&access, masks),
        vec![AccessRow {
            allowed: false,
            denied: true,
        }]
    );
}
