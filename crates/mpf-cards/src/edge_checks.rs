//! Edge-case tests for the `mpf-cards` port.
//!
//! These tests verify boundary conditions and corner cases that are not
//! covered by the oracle vectors, ensuring the port handles all integer
//! regimes correctly.

use super::*;

#[test]
fn card_index_macros_extract_suit_and_face() {
    assert_eq!((suit_from_card(0), face_from_card(0)), (0, 0));
    assert_eq!((suit_from_card(3), face_from_card(3)), (3, 0));
    assert_eq!((suit_from_card(4), face_from_card(4)), (0, 1));
    assert_eq!((suit_from_card(51), face_from_card(51)), (3, 12));
}

#[test]
fn oracle_output_matches_probe_format() {
    assert_eq!(
        oracle_expected_output(),
        "card_0=suit=0,face=0\ncard_3=suit=3,face=0\ncard_4=suit=0,face=1\ncard_51=suit=3,face=12\ninvalid_card=0\ninvalid_mode=0"
    );
}

#[test]
fn card_zero_is_valid() {
    let result = resolve_draw_args(0, 0, 71, 96, 71, 96);
    assert!(result.is_ok(), "card=0 should be valid");
}

#[test]
fn card_one_is_valid() {
    let result = resolve_draw_args(1, 0, 71, 96, 71, 96);
    assert!(result.is_ok(), "card=1 should be valid");
}

#[test]
fn card_51_is_valid() {
    let result = resolve_draw_args(51, 0, 71, 96, 71, 96);
    assert!(result.is_ok(), "card=51 should be valid");
}

#[test]
fn card_52_is_valid() {
    let result = resolve_draw_args(52, 0, 71, 96, 71, 96);
    assert!(result.is_ok(), "card=52 should be valid");
}

#[test]
fn card_68_is_valid() {
    let result = resolve_draw_args(68, 0, 71, 96, 71, 96);
    assert!(result.is_ok(), "card=68 should be valid");
}

#[test]
fn card_69_is_invalid() {
    let result = resolve_draw_args(69, 0, 71, 96, 71, 96);
    assert!(matches!(result, Err(DrawError::InvalidCard)));
}

#[test]
fn card_neg_one_is_invalid() {
    let result = resolve_draw_args(-1, 0, 71, 96, 71, 96);
    assert!(matches!(result, Err(DrawError::InvalidCard)));
}

#[test]
fn mode_7_is_valid() {
    let result = resolve_draw_args(0, 7, 71, 96, 71, 96);
    assert!(result.is_ok(), "mode=7 should be valid");
}

#[test]
fn mode_neg_one_is_invalid() {
    let result = resolve_draw_args(0, -1, 71, 96, 71, 96);
    assert!(matches!(result, Err(DrawError::InvalidMode)));
}

#[test]
fn mode_8_is_invalid() {
    let result = resolve_draw_args(0, 8, 71, 96, 71, 96);
    assert!(matches!(result, Err(DrawError::InvalidMode)));
}

#[test]
fn resolve_draw_delegates_with_default_size() {
    let result = resolve_draw(5, 0, 71, 96);
    let args = result.expect("card=5 mode=0 should be valid");
    assert_eq!(args.card, 5);
    assert!(args.round_corners, "dx=dy=card size should round corners");
}

#[test]
fn resolve_draw_propagates_card_error() {
    assert!(matches!(
        resolve_draw(69, 0, 71, 96),
        Err(DrawError::InvalidCard)
    ));
}

#[test]
fn resolve_draw_propagates_mode_error() {
    assert!(matches!(
        resolve_draw(0, 8, 71, 96),
        Err(DrawError::InvalidMode)
    ));
}

#[test]
fn dx_equals_card_width_round_corners_true() {
    let result = resolve_draw_args(0, 0, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(
        args.round_corners,
        "dx==card_width should make round_corners true"
    );
}

#[test]
fn dy_equals_card_height_round_corners_true() {
    let result = resolve_draw_args(0, 0, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(
        args.round_corners,
        "dy==card_height should make round_corners true"
    );
}

#[test]
fn dx_not_equal_card_width_round_corners_false() {
    let result = resolve_draw_args(0, 0, 70, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(
        !args.round_corners,
        "dx!=card_width should make round_corners false"
    );
}

#[test]
fn dy_not_equal_card_height_round_corners_false() {
    let result = resolve_draw_args(0, 0, 71, 95, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(
        !args.round_corners,
        "dy!=card_height should make round_corners false"
    );
}

#[test]
fn faceup_no_change_card() {
    let result = resolve_draw_args(5, 0, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(args.card, 5, "FACEUP should not change card index");
}

#[test]
fn ghost_card_changes_to_free_mask() {
    let result = resolve_draw_args(5, 3, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_FREE_MASK,
        "GHOST should change card to CARD_FREE_MASK"
    );
}

#[test]
fn invisibleghost_card_changes_to_free_mask() {
    let result = resolve_draw_args(5, 5, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_FREE_MASK,
        "INVISIBLEGHOST should change card to CARD_FREE_MASK"
    );
}

#[test]
fn deckx_card_changes_to_back_x() {
    let result = resolve_draw_args(5, 6, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_BACK_THE_X,
        "DECKX should change card to CARD_BACK_THE_X"
    );
}

#[test]
fn decko_card_changes_to_back_o() {
    let result = resolve_draw_args(5, 7, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_BACK_THE_O,
        "DECKO should change card to CARD_BACK_THE_O"
    );
}

#[test]
fn remove_erase_true_draw_false() {
    let result = resolve_draw_args(5, 4, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(args.erase_flag, "REMOVE should set erase_flag=true");
    assert!(!args.draw_flag, "REMOVE should set draw_flag=false");
}

#[test]
fn hilite_raster_notsrc_copy() {
    let result = resolve_draw_args(5, 2, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.raster_op, NOTSRCCOPY,
        "HILITE should set raster_op=NOTSRCCOPY"
    );
}

#[test]
fn ghost_raster_src_and() {
    let result = resolve_draw_args(5, 3, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(args.raster_op, SRCAND, "GHOST should set raster_op=SRCAND");
}

#[test]
fn remove_raster_srccopy() {
    let result = resolve_draw_args(5, 4, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.raster_op, SRCCOPY,
        "REMOVE should set raster_op=SRCCOPY"
    );
}

#[test]
fn mode_flag_clearing() {
    // After mode &= ~MODEFLAG_DONT_ROUND_CORNERS, the high bit should be cleared.
    // Mode 0x80000001 should become 1, mode 0x80000002 should become 2, etc.
    let result = resolve_draw_args(0, -2147483647, 71, 96, 71, 96); // 0x80000001 → mode=1
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(
        !args.round_corners,
        "high bit cleared, dx/dy match but flag was set"
    );
    // mode 1 = FACEDOWN, so raster_op = SRCCOPY
    assert_eq!(
        args.raster_op, SRCCOPY,
        "mode 1 after masking should be SRCCOPY"
    );
}

#[test]
fn mode_flag_clearing_highest_bit() {
    // Mode 0x80000000 should become 0 after masking
    let result = resolve_draw_args(0, -2147483648, 71, 96, 71, 96);
    assert!(result.is_ok());
    let args = result.unwrap();
    assert!(!args.round_corners, "high bit set → round_corners false");
    assert_eq!(
        args.raster_op, SRCCOPY,
        "mode 0 after masking should be SRCCOPY"
    );
}

#[test]
fn round_corners_with_hilite_mode_flag() {
    // MODE_HILITE (2) with MODEFLAG_DONT_ROUND_CORNERS set → mode becomes 2 after masking,
    // round_corners = false (high bit was set), raster_op = NOTSRCCOPY (HILITE)
    let result = resolve_draw_args(0, -2147483646, 71, 96, 71, 96); // 0x80000002 → mode=2
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.raster_op, NOTSRCCOPY,
        "HILITE should set raster_op=NOTSRCCOPY regardless of flag"
    );
    assert!(
        !args.round_corners,
        "high bit set should disable round corners"
    );
}

#[test]
fn round_corners_with_ghost_mode_flag() {
    // MODE_GHOST (3) with MODEFLAG_DONT_ROUND_CORNERS set → mode becomes 3 after masking,
    // round_corners = false, card = CARD_FREE_MASK, raster = SRCAND
    let result = resolve_draw_args(5, -2147483645, 71, 96, 71, 96); // 0x80000003 → mode=3
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_FREE_MASK,
        "GHOST should change card to CARD_FREE_MASK"
    );
    assert_eq!(args.raster_op, SRCAND, "GHOST should set raster_op=SRCAND");
    assert!(
        !args.round_corners,
        "high bit set should disable round corners"
    );
}

#[test]
fn round_corners_with_deckx_mode_flag() {
    // MODE_DECKX (6) with MODEFLAG_DONT_ROUND_CORNERS set → mode becomes 6 after masking,
    // round_corners = false, card = CARD_BACK_THE_X, raster = SRCCOPY
    let result = resolve_draw_args(5, -2147483642, 71, 96, 71, 96); // 0x80000006 → mode=6
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_BACK_THE_X,
        "DECKX should change card to CARD_BACK_THE_X"
    );
    assert_eq!(
        args.raster_op, SRCCOPY,
        "DECKX should set raster_op=SRCCOPY"
    );
    assert!(
        !args.round_corners,
        "high bit set should disable round corners"
    );
}

#[test]
fn round_corners_with_decko_mode_flag() {
    // MODE_DECKO (7) with MODEFLAG_DONT_ROUND_CORNERS set → mode becomes 7 after masking,
    // round_corners = false, card = CARD_BACK_THE_O, raster = SRCCOPY
    let result = resolve_draw_args(5, -2147483641, 71, 96, 71, 96); // 0x80000007 → mode=7
    assert!(result.is_ok());
    let args = result.unwrap();
    assert_eq!(
        args.card, CARD_BACK_THE_O,
        "DECKO should change card to CARD_BACK_THE_O"
    );
    assert_eq!(
        args.raster_op, SRCCOPY,
        "DECKO should set raster_op=SRCCOPY"
    );
    assert!(
        !args.round_corners,
        "high bit set should disable round corners"
    );
}

#[test]
fn cdt_animate_returns_false() {
    assert!(
        !super::cdt_animate(),
        "cdtAnimate should return FALSE like Wine's stub"
    );
}

#[test]
fn planner_helpers_cover_all_execution_shapes() {
    assert_eq!(
        erase_rect(10, 20, 71, 96),
        Rect {
            left: 10,
            top: 20,
            right: 80,
            bottom: 115,
        },
        "erase geometry should use card dimensions minus one"
    );
    assert_eq!(
        round_corner_clip_rects(10, 20, 71, 96),
        [
            Rect {
                left: 10,
                top: 22,
                right: 81,
                bottom: 114
            },
            Rect {
                left: 12,
                top: 20,
                right: 79,
                bottom: 21
            },
            Rect {
                left: 11,
                top: 21,
                right: 80,
                bottom: 22
            },
            Rect {
                left: 11,
                top: 114,
                right: 80,
                bottom: 115
            },
            Rect {
                left: 12,
                top: 115,
                right: 79,
                bottom: 116
            },
        ],
        "rounded corners should use Wine's five rectangles in order"
    );

    let complete_init = plan_init(None);
    assert!(complete_init.success, "all resource IDs should initialize");
    assert_eq!(
        complete_init.loaded_cards,
        (0..=CARD_MAX).collect::<Vec<_>>()
    );
    assert!(complete_init.cleanup_cards.is_empty());

    let failed_init = plan_init(Some(2));
    assert!(
        !failed_init.success,
        "a missing in-range resource should fail"
    );
    assert_eq!(failed_init.loaded_cards, vec![0, 1]);
    assert_eq!(failed_init.cleanup_cards, vec![0, 1]);
    assert!(
        plan_init(Some(-1)).success,
        "out-of-range failure indices are ignored"
    );

    let face_up = plan_draw_ext(10, 20, 71, 96, 5, MODE_FACEUP, 0, 71, 96)
        .expect("valid face-up draw should plan");
    assert_eq!(face_up.args.card, 5);
    assert!(face_up.erase.is_none());
    assert!(matches!(
        face_up.blit.map(|blit| blit.kind),
        Some(BlitKind::BitBlt {
            width: 71,
            height: 96
        })
    ));
    assert!(face_up.blit.is_some_and(|blit| blit.clip_rects.is_some()));

    let stretched = plan_draw_ext(10, 20, 72, 96, 5, MODE_FACEUP, 0, 71, 96)
        .expect("valid stretched draw should plan");
    assert!(matches!(
        stretched.blit.map(|blit| blit.kind),
        Some(BlitKind::StretchBlt {
            dest_width: 72,
            dest_height: 96,
            src_width: 71,
            src_height: 96,
        })
    ));
    assert!(stretched.blit.is_some_and(|blit| blit.clip_rects.is_none()));

    let ghost = plan_draw_ext(10, 20, 100, 130, 5, MODE_GHOST, 0x1234, 71, 96)
        .expect("valid ghost draw should plan");
    assert!(ghost.erase.is_some());
    assert_eq!(ghost.blit.map(|blit| blit.card), Some(CARD_FREE_MASK));

    let removed = plan_draw_ext(10, 20, 71, 96, 5, MODE_REMOVE, 0x1234, 71, 96)
        .expect("remove mode should plan an erase");
    assert!(removed.erase.is_some());
    assert!(removed.blit.is_none());

    let unrounded = plan_draw_ext(
        10,
        20,
        71,
        96,
        5,
        MODE_FACEUP | MODEFLAG_DONT_ROUND_CORNERS,
        0,
        71,
        96,
    )
    .expect("valid unrounded draw should plan");
    assert!(unrounded.blit.is_some_and(|blit| blit.clip_rects.is_none()));

    let default_size =
        plan_draw(10, 20, 5, MODE_FACEUP, 0, 71, 96).expect("default-size draw should plan");
    assert_eq!(default_size.args, face_up.args);
}

#[test]
fn public_value_derived_impls_and_error_metadata_are_exercised() {
    let size = CardSize {
        width: 71,
        height: 96,
    };
    assert_eq!(size.clone(), size);
    assert!(format!("{size:?}").contains("width: 71"));
    assert_eq!(
        CardSize::default(),
        CardSize {
            width: 0,
            height: 0
        }
    );

    let library = CardsLibrary::<i32>::default();
    assert!(format!("{library:?}").contains("card_size"));

    let args = DrawArgs {
        card: 5,
        erase_flag: false,
        draw_flag: true,
        raster_op: SRCCOPY,
        round_corners: true,
    };
    assert_eq!(args.clone(), args);
    assert!(format!("{args:?}").contains("card: 5"));

    let rect = Rect {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    assert_eq!(rect.clone(), rect);
    assert!(format!("{rect:?}").contains("right: 3"));

    let erase = ErasePlan {
        rect,
        color: 0x1234,
    };
    assert_eq!(erase.clone(), erase);
    assert!(format!("{erase:?}").contains("color: 4660"));

    let bit_blt = BlitKind::BitBlt {
        width: 71,
        height: 96,
    };
    let stretch_blt = BlitKind::StretchBlt {
        dest_width: 100,
        dest_height: 130,
        src_width: 71,
        src_height: 96,
    };
    assert_eq!(bit_blt.clone(), bit_blt);
    assert_eq!(stretch_blt.clone(), stretch_blt);
    assert!(format!("{bit_blt:?}").contains("BitBlt"));
    assert!(format!("{stretch_blt:?}").contains("StretchBlt"));

    let blit = BlitPlan {
        card: 5,
        x: 1,
        y: 2,
        kind: bit_blt,
        raster_op: SRCCOPY,
        bk_color: 0,
        clip_rects: Some([rect; 5]),
    };
    assert_eq!(blit.clone(), blit);
    assert!(format!("{blit:?}").contains("card: 5"));

    let draw = DrawPlan {
        args,
        erase: Some(erase),
        blit: Some(blit),
    };
    assert_eq!(draw.clone(), draw);
    assert!(format!("{draw:?}").contains("erase: Some"));

    let init = InitPlan {
        loaded_cards: vec![0, 1],
        cleanup_cards: vec![0],
        success: false,
    };
    assert_eq!(init.clone(), init);
    assert!(format!("{init:?}").contains("success: false"));

    let errors = [
        CardsError::InvalidCard,
        CardsError::InvalidMode,
        CardsError::BitmapResourceUnavailable { resource_id: 1 },
        CardsError::CompatibleDcCreationFailed,
        CardsError::BitmapNotLoaded { card: 2 },
        CardsError::BitmapSelectionFailed { card: 3 },
    ];
    for error in errors {
        assert_eq!(error, error.clone());
        assert!(!format!("{error:?}").is_empty());
        assert!(!error.to_string().is_empty());
        let _ = error.kind();
        assert_eq!(error.raw_os_error(), None);
        assert!(std::error::Error::source(&error).is_none());
    }
}
