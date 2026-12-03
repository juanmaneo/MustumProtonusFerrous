//! Tests for the page, dialog, resource and module-level behavior of Wine's `aclui_main.c`,
//! `resource.h`, `aclui.rc`, `aclui.spec` and `include/aclui.h`, `include/prsht.h`,
//! `include/commctrl.h` and `include/winnt.h`.
//!
//! Wine 11.22 ships no `dlls/aclui/tests` directory, so every expectation here is derived from
//! reading those sources, not from an upstream conformance test.

use mpf_aclui::*;
use std::cell::RefCell;

fn ace(ace_type: u8, sid: u32, mask: u32) -> Ace<u32> {
    Ace {
        ace_type,
        sid,
        mask,
    }
}

#[test]
fn header_constants_match_wine_headers() {
    assert_eq!(SI_PAGE_TITLE, 0x0000_0800);
    assert_eq!(SI_ACCESS_GENERAL, 0x0002_0000);
    assert_eq!(PSP_DEFAULT, 0x0000);
    assert_eq!(PSP_USETITLE, 0x0008);
    assert_eq!(PSP_USECALLBACK, 0x0080);
    assert_eq!(PSPCB_ADDREF, 0);
    assert_eq!(PSPCB_RELEASE, 1);
    assert_eq!(PSPCB_CREATE, 2);
    assert_eq!(PSH_DEFAULT, 0x0000);
    assert_eq!(LVIS_FOCUSED, 0x0001);
    assert_eq!(LVIS_SELECTED, 0x0002);
}

#[test]
fn resource_ids_match_resource_h() {
    assert_eq!(IDD_SECURITY_PROPERTIES, 100);
    assert_eq!(IDC_USERS, 101);
    assert_eq!(IDC_ACE_USER, 110);
    assert_eq!(IDC_ACE, 111);
    assert_eq!(IDS_PERMISSION_FOR, 1000);
    assert_eq!(IDB_USER_ICONS, 2000);
    assert_eq!(IDB_CHECKBOX, 2001);
}

#[test]
fn iid_security_information_matches_aclui_h() {
    assert_eq!(
        IID_ISECURITY_INFORMATION,
        Guid {
            data1: 0x965f_c360,
            data2: 0x16ff,
            data3: 0x11d0,
            data4: [0x91, 0xcb, 0x00, 0xaa, 0x00, 0xbb, 0xb7, 0x23],
        }
    );
}

#[test]
fn only_the_real_page_title_flag_selects_the_title() {
    // 0x40 is SI_OWNER_READONLY in aclui.h, not SI_PAGE_TITLE.
    assert_eq!(page_title_flags(0x0000_0040), 0);
    assert_eq!(page_title_flags(SI_PAGE_TITLE), PSP_USETITLE);
    assert_eq!(page_title_text(0, Some("ignored")), None);
    assert_eq!(
        page_title_text(SI_PAGE_TITLE, Some("Security")),
        Some("Security")
    );
    assert_eq!(page_title_text(SI_PAGE_TITLE, None), None);
}

#[test]
fn security_page_flags_always_use_callback() {
    assert_eq!(security_page_flags(0), PSP_DEFAULT | PSP_USECALLBACK);
    assert_eq!(
        security_page_flags(SI_PAGE_TITLE),
        PSP_DEFAULT | PSP_USECALLBACK | PSP_USETITLE
    );
}

#[test]
fn permission_for_text_substitutes_the_object_name() {
    assert_eq!(PERMISSION_FOR_FORMAT, "Permissions for %1");
    assert_eq!(permission_for_text("Alice"), "Permissions for Alice");
    assert_eq!(permission_for_text(""), "Permissions for ");
}

#[test]
fn sid_name_use_maps_to_wine_values_and_user_icons() {
    assert_eq!(SidNameUse::from_raw(1), SidNameUse::User);
    assert_eq!(SidNameUse::from_raw(2), SidNameUse::Group);
    assert_eq!(SidNameUse::from_raw(3), SidNameUse::Domain);
    assert_eq!(SidNameUse::from_raw(4), SidNameUse::Alias);
    assert_eq!(SidNameUse::from_raw(5), SidNameUse::WellKnownGroup);
    assert_eq!(SidNameUse::from_raw(6), SidNameUse::DeletedAccount);
    assert_eq!(SidNameUse::from_raw(7), SidNameUse::Invalid);
    assert_eq!(SidNameUse::from_raw(8), SidNameUse::Unknown);
    assert_eq!(SidNameUse::from_raw(9), SidNameUse::Other(9));

    assert_eq!(SidNameUse::Group.user_icon_index(), 0);
    assert_eq!(SidNameUse::WellKnownGroup.user_icon_index(), 0);
    assert_eq!(SidNameUse::User.user_icon_index(), 1);
    assert_eq!(SidNameUse::Alias.user_icon_index(), 1);
    assert_eq!(SidNameUse::Other(9).user_icon_index(), 1);
}

#[test]
fn list_layout_matches_security_page_init_dlg() {
    assert_eq!(
        ACE_COLUMNS,
        [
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
        ]
    );
    assert_eq!(
        USER_IMAGE_LIST,
        ImageListSpec {
            width: 18,
            height: 18,
            image_count: 2,
            flags: 0x0000_0021,
            mask_color: 0x00ff_00ff,
            bitmap_resource: IDB_USER_ICONS,
        }
    );
}

#[test]
fn access_row_cells_are_x_or_dash() {
    let allowed = AccessRow {
        allowed: true,
        denied: false,
    };
    assert_eq!(allowed.allowed_text(), "X");
    assert_eq!(allowed.denied_text(), "-");
}

#[test]
fn notify_updates_only_when_selection_is_gained() {
    let changed = |old_state, new_state| {
        notify_decision(Notification::UsersListItemChanged {
            old_state,
            new_state,
        })
    };
    assert_eq!(
        changed(0, LVIS_SELECTED),
        NotifyDecision {
            handled: true,
            update_access_list: true,
        }
    );
    assert_eq!(
        changed(LVIS_FOCUSED, LVIS_FOCUSED | LVIS_SELECTED),
        NotifyDecision {
            handled: true,
            update_access_list: true,
        }
    );
    for (old, new) in [
        (LVIS_SELECTED, LVIS_SELECTED),
        (LVIS_SELECTED, 0),
        (0, LVIS_FOCUSED),
    ] {
        assert_eq!(
            changed(old, new),
            NotifyDecision {
                handled: true,
                update_access_list: false,
            },
            "old {old:#x} new {new:#x}"
        );
    }
    assert_eq!(
        notify_decision(Notification::Other),
        NotifyDecision {
            handled: false,
            update_access_list: false,
        }
    );
}

#[test]
fn init_plan_runs_every_step_and_selects_first_user() {
    assert_eq!(
        security_page_init_plan(Ok(()), || Ok(()), || true, || 2),
        Ok(vec![
            InitStep::UsersListSetup,
            InitStep::UserImageList,
            InitStep::PopulateUsers,
            InitStep::AceListSetup,
            InitStep::PopulateAccessList,
            InitStep::SelectFirstUser,
        ])
    );
}

#[test]
fn init_plan_skips_selection_without_users() {
    assert_eq!(
        security_page_init_plan(Ok(()), || Ok(()), || true, || 0),
        Ok(vec![
            InitStep::UsersListSetup,
            InitStep::UserImageList,
            InitStep::PopulateUsers,
            InitStep::AceListSetup,
            InitStep::PopulateAccessList,
        ])
    );
}

#[test]
fn init_plan_stops_silently_when_image_list_fails() {
    assert_eq!(
        security_page_init_plan(
            Ok(()),
            || Ok(()),
            || false,
            || { panic!("users must not be populated") }
        ),
        Ok(vec![InitStep::UsersListSetup])
    );
}

#[test]
fn init_plan_reports_callback_failures_before_any_step() {
    assert_eq!(
        security_page_init_plan(
            Err(SecurityCallError::new("sd")),
            || panic!("access rights must not run"),
            || panic!("image list must not run"),
            || 0
        ),
        Err(SecurityPageError::SecurityDescriptor(
            SecurityCallError::new("sd")
        ))
    );
    assert_eq!(
        security_page_init_plan(
            Ok(()),
            || Err(SecurityCallError::new("rights")),
            || panic!("image list must not run"),
            || 0
        ),
        Err(SecurityPageError::AccessRights(SecurityCallError::new(
            "rights"
        )))
    );
}

#[test]
fn page_users_dedups_and_assigns_icons_from_name_use() {
    let dacl = [
        ace(ACCESS_ALLOWED_ACE_TYPE, 1, 0),
        ace(0x2, 9, 0),
        ace(ACCESS_DENIED_ACE_TYPE, 2, 0),
        ace(ACCESS_DENIED_ACE_TYPE, 1, 0),
    ];
    let users = page_users(dacl.iter().map(Ok::<_, ()>), |sid| {
        let name_use = if *sid == 1 {
            SidNameUse::Group
        } else {
            SidNameUse::User
        };
        Some((format!("sid{sid}"), name_use))
    });
    let seen: Vec<_> = users
        .iter()
        .map(|user| (*user.sid, user.name.clone(), user.icon_index))
        .collect();
    assert_eq!(
        seen,
        vec![(1, "sid1".to_owned(), 0), (2, "sid2".to_owned(), 1)]
    );
}

#[test]
fn page_users_failed_lookup_is_not_recorded_so_duplicates_are_retried() {
    let dacl = [
        ace(ACCESS_ALLOWED_ACE_TYPE, 7, 0),
        ace(ACCESS_ALLOWED_ACE_TYPE, 8, 0),
        ace(ACCESS_DENIED_ACE_TYPE, 7, 0),
    ];
    let lookups = RefCell::new(Vec::new());
    let users = page_users(dacl.iter().map(Ok::<_, ()>), |sid| {
        lookups.borrow_mut().push(*sid);
        (*sid == 8).then(|| ("eight".to_owned(), SidNameUse::User))
    });
    assert_eq!(users.len(), 1);
    assert_eq!(*users[0].sid, 8);
    assert_eq!(*lookups.borrow(), vec![7, 8, 7]);
}

#[test]
fn page_users_stops_at_first_ace_error() {
    let first = ace(ACCESS_ALLOWED_ACE_TYPE, 1, 0);
    let second = ace(ACCESS_ALLOWED_ACE_TYPE, 2, 0);
    let results = vec![Ok(&first), Err("GetAce"), Ok(&second)];
    let users = page_users(results, |_| Some((String::from("n"), SidNameUse::User)));
    assert_eq!(users.len(), 1);
    assert_eq!(*users[0].sid, 1);
}

#[test]
fn page_callback_releases_only_on_release_message() {
    assert_eq!(
        security_page_callback_decision(PSPCB_RELEASE),
        PageCallbackOutcome {
            release_page: true,
            result: 1,
        }
    );
    for msg in [PSPCB_ADDREF, PSPCB_CREATE, 99] {
        assert_eq!(
            security_page_callback_decision(msg),
            PageCallbackOutcome {
                release_page: false,
                result: 1,
            },
            "msg {msg}"
        );
    }
}

#[test]
fn create_security_page_refcounts_follow_wine_order() {
    let log = RefCell::new(Vec::new());

    let ok = create_security_page_with_refs(
        Ok(()),
        || log.borrow_mut().push("addref"),
        || {
            log.borrow_mut().push("create");
            Ok(())
        },
        || log.borrow_mut().push("release"),
    );
    assert_eq!(ok, Ok(()));
    assert_eq!(*log.borrow(), vec!["addref", "create"]);

    log.borrow_mut().clear();
    let failed = create_security_page_with_refs(
        Ok(()),
        || log.borrow_mut().push("addref"),
        || {
            log.borrow_mut().push("create");
            Err(SecurityCallError::new("page"))
        },
        || log.borrow_mut().push("release"),
    );
    assert_eq!(
        failed,
        Err(SecurityPageError::PageCreation(SecurityCallError::new(
            "page"
        )))
    );
    assert_eq!(*log.borrow(), vec!["addref", "create", "release"]);

    log.borrow_mut().clear();
    let no_info = create_security_page_with_refs(
        Err(SecurityCallError::new("info")),
        || log.borrow_mut().push("addref"),
        || {
            log.borrow_mut().push("create");
            Ok(())
        },
        || log.borrow_mut().push("release"),
    );
    assert_eq!(
        no_info,
        Err(SecurityPageError::ObjectInformation(
            SecurityCallError::new("info")
        ))
    );
    assert!(log.borrow().is_empty(), "no reference is taken on failure");
}

#[test]
fn edit_security_result_treats_minus_one_as_failure() {
    assert!(edit_security_result(0));
    assert!(edit_security_result(1));
    assert!(!edit_security_result(-1));
}

#[test]
fn access_names_match_init_access_list_buffer_rules() {
    let entry = |flags, name| NamedAccessEntry {
        access: AccessEntry { mask: 1, flags },
        name,
    };
    let long = "a".repeat(300);
    let accesses = [
        entry(0, AccessName::Literal("hidden")),
        entry(SI_ACCESS_GENERAL, AccessName::ResourceId(1)),
        entry(SI_ACCESS_GENERAL, AccessName::ResourceId(2)),
        entry(SI_ACCESS_GENERAL, AccessName::ResourceId(3)),
        entry(SI_ACCESS_GENERAL, AccessName::Literal(&long)),
    ];
    let rows = access_list_rows_lenient(&accesses, |id| match id {
        1 => Some("Read".to_owned()),
        2 => None,
        _ => Some("b".repeat(300)),
    });
    assert_eq!(
        rows,
        vec!["Read".to_owned(), String::new(), "b".repeat(255), long,],
        "a failed LoadStringW leaves an empty row, resource text keeps 255 units, and literal \
         names are passed through unchanged"
    );
}

#[test]
fn security_page_free_releases_every_owned_resource_in_wine_order() {
    assert_eq!(
        security_page_free_steps(2, true),
        vec![
            FreeStep::UserName(0),
            FreeStep::UserName(1),
            FreeStep::UserArray,
            FreeStep::Descriptor,
            FreeStep::ImageList,
            FreeStep::Security,
            FreeStep::Page,
        ]
    );
    assert_eq!(
        security_page_free_steps(0, false),
        vec![
            FreeStep::UserArray,
            FreeStep::Descriptor,
            FreeStep::Security,
            FreeStep::Page
        ]
    );
}

#[test]
fn security_dialog_template_matches_aclui_rc() {
    assert_eq!(SECURITY_DIALOG_TEMPLATE_ID, IDD_SECURITY_PROPERTIES);
    assert_eq!(SECURITY_DIALOG_CAPTION, "Security");
    assert_eq!((SECURITY_DIALOG_WIDTH, SECURITY_DIALOG_HEIGHT), (240, 215));
    assert_eq!(SECURITY_DIALOG_FONT, (8, "MS Shell Dlg"));
    let users = SECURITY_DIALOG_CONTROLS
        .iter()
        .find(|control| control.id == Some(IDC_USERS))
        .unwrap();
    assert_eq!(users.kind, DialogControlKind::ListView);
    assert_eq!(
        users.rect,
        DialogRect {
            x: 5,
            y: 17,
            width: 230,
            height: 63
        }
    );
    let user_name = SECURITY_DIALOG_CONTROLS
        .iter()
        .find(|control| control.id == Some(IDC_ACE_USER))
        .unwrap();
    assert_eq!(user_name.kind, DialogControlKind::Static);
    assert_eq!(
        user_name.rect,
        DialogRect {
            x: 5,
            y: 105,
            width: 110,
            height: 10
        }
    );
    let ace = SECURITY_DIALOG_CONTROLS
        .iter()
        .find(|control| control.id == Some(IDC_ACE))
        .unwrap();
    assert_eq!(ace.kind, DialogControlKind::ListView);
    assert_eq!(
        ace.rect,
        DialogRect {
            x: 5,
            y: 115,
            width: 230,
            height: 95
        }
    );
}
