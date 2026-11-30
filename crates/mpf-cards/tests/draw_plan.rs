//! Integration tests for `cdtDrawExt` / `cdtDraw` draw planning in `mpf-cards`.

use mpf_cards::{
    erase_rect, plan_draw, plan_draw_ext, plan_init, round_corner_clip_rects, BlitKind, BlitPlan,
    DrawArgs, DrawError, DrawPlan, ErasePlan, Rect, CARD_BACK_THE_O, CARD_BACK_THE_X,
    CARD_FREE_MASK, CARD_MAX, MODEFLAG_DONT_ROUND_CORNERS, MODE_DECKO, MODE_DECKX, MODE_FACEUP,
    MODE_GHOST, MODE_HILITE, MODE_INVISIBLEGHOST, MODE_REMOVE, NOTSRCCOPY, SRCAND, SRCCOPY,
};

#[test]
fn init_plan_loads_every_bitmap_in_index_order_on_success() {
    let plan = plan_init(None);

    assert!(plan.success);
    assert_eq!(plan.loaded_cards, (0..=CARD_MAX).collect::<Vec<_>>());
    assert!(plan.cleanup_cards.is_empty());
}

#[test]
fn init_plan_stops_at_missing_bitmap_and_cleans_loaded_slots() {
    for missing in [0, 17, CARD_MAX] {
        let plan = plan_init(Some(missing));
        let loaded: Vec<_> = (0..missing).collect();

        assert!(!plan.success, "missing bitmap {missing} should fail init");
        assert_eq!(plan.loaded_cards, loaded);
        assert_eq!(plan.cleanup_cards, loaded);
    }
}

#[test]
fn init_plan_ignores_out_of_range_missing_index() {
    assert!(plan_init(Some(-1)).success);
    assert!(plan_init(Some(CARD_MAX + 1)).success);
}

#[test]
fn erase_rect_uses_card_dimensions_minus_one() {
    assert_eq!(
        erase_rect(10, 20, 71, 96),
        Rect {
            left: 10,
            top: 20,
            right: 80,
            bottom: 115,
        },
        "erase_rect should compute (x, y, x + card_width - 1, y + card_height - 1)"
    );
}

#[test]
fn round_corner_clip_rects_match_wine_five_rects() {
    let rects = round_corner_clip_rects(10, 20, 71, 96);
    assert_eq!(
        rects,
        [
            Rect {
                left: 10,
                top: 22,
                right: 81,
                bottom: 114,
            },
            Rect {
                left: 12,
                top: 20,
                right: 79,
                bottom: 21,
            },
            Rect {
                left: 11,
                top: 21,
                right: 80,
                bottom: 22,
            },
            Rect {
                left: 11,
                top: 114,
                right: 80,
                bottom: 115,
            },
            Rect {
                left: 12,
                top: 115,
                right: 79,
                bottom: 116,
            },
        ],
        "clip rects should match the five Wine RGN_OR rectangles in order"
    );
}

#[test]
fn round_corner_clip_rects_notches_only_corner_pixels() {
    let w = 71;
    let h = 96;
    let rects = round_corner_clip_rects(0, 0, w, h);
    let contains = |px: i32, py: i32| -> bool {
        rects
            .iter()
            .any(|r| px >= r.left && px < r.right && py >= r.top && py < r.bottom)
    };

    for py in 0..h {
        for px in 0..w {
            let is_corner_notch = (px == 0 && (py <= 1 || py >= h - 2))
                || (px == 1 && (py == 0 || py == h - 1))
                || (px == w - 2 && (py == 0 || py == h - 1))
                || (px == w - 1 && (py <= 1 || py >= h - 2));
            assert_eq!(
                contains(px, py),
                !is_corner_notch,
                "pixel ({px}, {py}) clip inclusion mismatch"
            );
        }
    }
}

#[test]
fn plan_draw_ext_faceup_default_size_selects_bitblt_and_clip_rects() {
    let plan = plan_draw_ext(10, 20, 71, 96, 5, MODE_FACEUP, 0x0000_8000, 71, 96)
        .expect("valid faceup draw should produce a plan");

    assert_eq!(
        plan,
        DrawPlan {
            args: DrawArgs {
                card: 5,
                erase_flag: false,
                draw_flag: true,
                raster_op: SRCCOPY,
                round_corners: true,
            },
            erase: None,
            blit: Some(BlitPlan {
                card: 5,
                x: 10,
                y: 20,
                kind: BlitKind::BitBlt {
                    width: 71,
                    height: 96,
                },
                raster_op: SRCCOPY,
                bk_color: 0x0000_8000,
                clip_rects: Some(round_corner_clip_rects(10, 20, 71, 96)),
            }),
        }
    );
}

#[test]
fn plan_draw_ext_dont_round_corners_keeps_bitblt_without_clip() {
    let plan = plan_draw_ext(
        0,
        0,
        71,
        96,
        12,
        MODE_HILITE | MODEFLAG_DONT_ROUND_CORNERS,
        0x00FF_FFFF,
        71,
        96,
    )
    .expect("valid hilite draw with DONT_ROUND_CORNERS should succeed");

    let blit = plan.blit.expect("hilite should emit a blit step");
    assert_eq!(
        blit.kind,
        BlitKind::BitBlt {
            width: 71,
            height: 96,
        },
        "1:1 size with DONT_ROUND_CORNERS should still select BitBlt"
    );
    assert_eq!(blit.raster_op, NOTSRCCOPY);
    assert_eq!(blit.bk_color, 0x00FF_FFFF);
    assert_eq!(blit.clip_rects, None);
    assert!(plan.erase.is_none());
}

#[test]
fn plan_draw_ext_dx_mismatch_selects_stretchblt_and_no_clip() {
    let plan = plan_draw_ext(5, 8, 142, 96, 0, MODE_FACEUP, 0, 71, 96)
        .expect("stretched dx draw should succeed");

    let blit = plan.blit.expect("faceup should emit a blit step");
    assert_eq!(
        blit.kind,
        BlitKind::StretchBlt {
            dest_width: 142,
            dest_height: 96,
            src_width: 71,
            src_height: 96,
        }
    );
    assert_eq!(blit.clip_rects, None);
}

#[test]
fn plan_draw_ext_dy_mismatch_selects_stretchblt_and_no_clip() {
    let plan = plan_draw_ext(5, 8, 71, 120, 0, MODE_FACEUP, 0, 71, 96)
        .expect("stretched dy draw should succeed");

    let blit = plan.blit.expect("faceup should emit a blit step");
    assert_eq!(
        blit.kind,
        BlitKind::StretchBlt {
            dest_width: 71,
            dest_height: 120,
            src_width: 71,
            src_height: 96,
        }
    );
    assert_eq!(blit.clip_rects, None);
}

#[test]
fn plan_draw_ext_ghost_stretched_erases_using_card_dimensions() {
    let plan = plan_draw_ext(10, 20, 100, 130, 3, MODE_GHOST, 0x0000_FF00, 71, 96)
        .expect("stretched ghost draw should succeed");

    assert_eq!(
        plan.erase,
        Some(ErasePlan {
            rect: Rect {
                left: 10,
                top: 20,
                right: 80,
                bottom: 115,
            },
            color: 0x0000_FF00,
        }),
        "Wine erase rect uses card_width/card_height - 1 even when dx/dy differ"
    );
    let blit = plan.blit.expect("ghost should also emit a blit step");
    assert_eq!(blit.card, CARD_FREE_MASK);
    assert_eq!(blit.raster_op, SRCAND);
    assert_eq!(
        blit.kind,
        BlitKind::StretchBlt {
            dest_width: 100,
            dest_height: 130,
            src_width: 71,
            src_height: 96,
        }
    );
    assert_eq!(blit.clip_rects, None);
}

#[test]
fn plan_draw_ext_remove_erases_without_blitting() {
    let plan = plan_draw_ext(4, 6, 71, 96, 10, MODE_REMOVE, 0x0011_2233, 71, 96)
        .expect("remove draw should succeed");

    assert_eq!(
        plan.erase,
        Some(ErasePlan {
            rect: Rect {
                left: 4,
                top: 6,
                right: 74,
                bottom: 101,
            },
            color: 0x0011_2233,
        })
    );
    assert_eq!(plan.blit, None, "MODE_REMOVE should not emit a blit step");
}

#[test]
fn plan_draw_ext_invisible_ghost_and_deck_modes_override_card() {
    let inv = plan_draw_ext(0, 0, 71, 96, 9, MODE_INVISIBLEGHOST, 0, 71, 96)
        .expect("invisible ghost should succeed");
    assert_eq!(inv.erase, None);
    let inv_blit = inv.blit.expect("invisible ghost should blit");
    assert_eq!(inv_blit.card, CARD_FREE_MASK);
    assert_eq!(inv_blit.raster_op, SRCAND);

    let deck_x =
        plan_draw_ext(0, 0, 71, 96, 9, MODE_DECKX, 0, 71, 96).expect("deck X should succeed");
    assert_eq!(
        deck_x.blit.expect("deck X should blit").card,
        CARD_BACK_THE_X
    );

    let deck_o =
        plan_draw_ext(0, 0, 71, 96, 9, MODE_DECKO, 0, 71, 96).expect("deck O should succeed");
    assert_eq!(
        deck_o.blit.expect("deck O should blit").card,
        CARD_BACK_THE_O
    );
}

#[test]
fn plan_draw_delegates_with_default_card_dimensions() {
    let via_draw =
        plan_draw(12, 34, 7, MODE_GHOST, 0x00AA_BBCC, 71, 96).expect("plan_draw should succeed");
    let via_ext = plan_draw_ext(12, 34, 71, 96, 7, MODE_GHOST, 0x00AA_BBCC, 71, 96)
        .expect("plan_draw_ext should succeed");
    assert_eq!(via_draw, via_ext);
}

#[test]
fn plan_draw_propagates_validation_errors() {
    assert_eq!(
        plan_draw_ext(0, 0, 71, 96, -1, MODE_FACEUP, 0, 71, 96),
        Err(DrawError::InvalidCard)
    );
    assert_eq!(
        plan_draw_ext(0, 0, 71, 96, 69, MODE_FACEUP, 0, 71, 96),
        Err(DrawError::InvalidCard)
    );
    assert_eq!(
        plan_draw_ext(0, 0, 71, 96, 0, 8, 0, 71, 96),
        Err(DrawError::InvalidMode)
    );
    assert_eq!(
        plan_draw(0, 0, -1, MODE_FACEUP, 0, 71, 96),
        Err(DrawError::InvalidCard)
    );
    assert_eq!(
        plan_draw(0, 0, 0, -1, 0, 71, 96),
        Err(DrawError::InvalidMode)
    );
}
