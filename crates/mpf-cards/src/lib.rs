//! Port of the portable logic in Wine's `dlls/cards/cards.c`.
//!
//! `cards.spec` exports 5 functions. Only `cdtDrawExt` and `cdtDraw` contain
//! deterministic logic; the others need OS resources (bitmaps, GDI) or are
//! stubs. The port extracts the argument validation, mode flag handling, the
//! mode → card/erase/draw/rasterOp state machine, the erase rectangle, the
//! 5-rectangle rounded-corner clip region, `do_blt` (`BitBlt` vs `StretchBlt`)
//! selection, and the card-index extraction macros from `cards.h`.
//!
//! Ported (2 of 5):
//! - `cdtDrawExt` argument checks, mode resolution, and draw planning: [`resolve_draw_args`], [`plan_draw_ext`]
//! - `cdtDraw` delegates to `cdtDrawExt` with default size: [`resolve_draw`], [`plan_draw`]
//! - `do_blt` blit mode selection, `eraseFlag` rect, and `roundCornersFlag` clip rects: [`BlitKind`], [`erase_rect`], [`round_corner_clip_rects`]
//! - `SUIT_FROM_CARD` and `FACE_FROM_CARD` from `cards.h`: [`suit_from_card`] and [`face_from_card`]
//!
//! Skipped (1 of 5):
//! - `cdtInit`: loads bitmaps from resources (LoadBitmapA, GetObjectA); needs OS
//!
//! Stubs:
//! - `cdtAnimate`: returns FALSE (Wine FIXME stub)
//! - `cdtTerm`: no-op in the portable port (no GDI bitmaps to free)

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

/// Maximum card index (0-51 = faces, 52 = ghost mask, 53-68 = backs).
pub const CARD_MAX: i32 = 68;

/// Ghost card mask (used for MODE_GHOST and MODE_INVISIBLEGHOST).
pub const CARD_FREE_MASK: i32 = 52;
/// "X" card back (used for MODE_DECKX).
pub const CARD_BACK_THE_X: i32 = 67;
/// "O" card back (used for MODE_DECKO).
pub const CARD_BACK_THE_O: i32 = 68;

/// Drawing modes.
pub const MODE_FACEUP: i32 = 0;
pub const MODE_FACEDOWN: i32 = 1;
pub const MODE_HILITE: i32 = 2;
pub const MODE_GHOST: i32 = 3;
pub const MODE_REMOVE: i32 = 4;
pub const MODE_INVISIBLEGHOST: i32 = 5;
pub const MODE_DECKX: i32 = 6;
pub const MODE_DECKO: i32 = 7;

/// Mode flag: when set, disables rounded-corner clipping.
pub const MODEFLAG_DONT_ROUND_CORNERS: i32 = -2147483648; // 0x8000_0000

/// GDI raster operation codes.
pub const SRCCOPY: u32 = 0x00CC_2094;
pub const NOTSRCCOPY: u32 = 0x0033_0006;
pub const SRCAND: u32 = 0x0088_00C6;

/// Error returned when the card index is out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawError {
    InvalidCard,
    InvalidMode,
}

/// Resolved draw arguments after mode processing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawArgs {
    /// Effective card index (may differ from input for MODE_GHOST, MODE_INVISIBLEGHOST, MODE_DECKX, MODE_DECKO).
    pub card: i32,
    /// Whether to erase the background before drawing.
    pub erase_flag: bool,
    /// Whether to draw the card bitmap.
    pub draw_flag: bool,
    /// Raster operation to use for the blit.
    pub raster_op: u32,
    /// Whether rounded-corner clipping applies (dx==card_width && dy==card_height && high bit of mode clear).
    pub round_corners: bool,
}

/// Resolves the `cdtDrawExt` arguments: validates `card` and `mode`, applies
/// `MODEFLAG_DONT_ROUND_CORNERS`, and runs the mode state machine to produce
/// the effective card index, erase/draw flags, and raster operation.
///
/// This is the portable core of `cdtDrawExt` (lines 101-141 of cards.c).
///
/// # Errors
/// - `DrawError::InvalidCard` if `card < 0 || card > CARD_MAX`
/// - `DrawError::InvalidMode` if `mode` (after clearing `MODEFLAG_DONT_ROUND_CORNERS`) is not in `MODE_FACEUP..=MODE_DECKO`
pub fn resolve_draw_args(
    card: i32,
    mode: i32,
    dx: i32,
    dy: i32,
    card_width: i32,
    card_height: i32,
) -> Result<DrawArgs, DrawError> {
    // roundCornersFlag = !(mode & MODEFLAG_DONT_ROUND_CORNERS) && (dx == cardWidth) && (dy == cardHeight)
    let round_corners =
        (mode & MODEFLAG_DONT_ROUND_CORNERS) == 0 && dx == card_width && dy == card_height;

    // mode &= ~MODEFLAG_DONT_ROUND_CORNERS
    let mode = mode & !MODEFLAG_DONT_ROUND_CORNERS;

    // Card range check
    if !(0..=CARD_MAX).contains(&card) {
        return Err(DrawError::InvalidCard);
    }

    // Mode range check
    if !(MODE_FACEUP..=MODE_DECKO).contains(&mode) {
        return Err(DrawError::InvalidMode);
    }

    // Mode state machine. The range check above guarantees `mode` is a valid
    // table index; each row is (card override, erase, draw, raster op).
    const MODE_TABLE: [(Option<i32>, bool, bool, u32); 8] = [
        /* MODE_FACEUP */ (None, false, true, SRCCOPY),
        /* MODE_FACEDOWN */ (None, false, true, SRCCOPY),
        /* MODE_HILITE */ (None, false, true, NOTSRCCOPY),
        /* MODE_GHOST */ (Some(CARD_FREE_MASK), true, true, SRCAND),
        /* MODE_REMOVE */ (None, true, false, SRCCOPY),
        /* MODE_INVISIBLEGHOST */ (Some(CARD_FREE_MASK), false, true, SRCAND),
        /* MODE_DECKX */ (Some(CARD_BACK_THE_X), false, true, SRCCOPY),
        /* MODE_DECKO */ (Some(CARD_BACK_THE_O), false, true, SRCCOPY),
    ];
    let (card_override, erase_flag, draw_flag, raster_op) = MODE_TABLE[mode as usize];
    let card = card_override.unwrap_or(card);

    Ok(DrawArgs {
        card,
        erase_flag,
        draw_flag,
        raster_op,
        round_corners,
    })
}

/// Convenience wrapper matching `cdtDraw` semantics: calls `resolve_draw_args`
/// with `dx = card_width` and `dy = card_height`.
pub fn resolve_draw(
    card: i32,
    mode: i32,
    card_width: i32,
    card_height: i32,
) -> Result<DrawArgs, DrawError> {
    resolve_draw_args(card, mode, card_width, card_height, card_width, card_height)
}

/// Axis-aligned rectangle matching Win32 `RECT` (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left X coordinate (inclusive).
    pub left: i32,
    /// Top Y coordinate (inclusive).
    pub top: i32,
    /// Right X coordinate (exclusive in GDI `FillRect` / `CreateRectRgn`).
    pub right: i32,
    /// Bottom Y coordinate (exclusive in GDI `FillRect` / `CreateRectRgn`).
    pub bottom: i32,
}

/// Solid-brush background erase step emitted by `cdtDrawExt` when `erase_flag` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErasePlan {
    /// Erase rectangle passed to `FillRect`: `(x, y, x + card_width - 1, y + card_height - 1)`.
    pub rect: Rect,
    /// `COLORREF` passed to `CreateSolidBrush`.
    pub color: u32,
}

/// Blit variant selected by `do_blt` in `cards.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlitKind {
    /// 1:1 `BitBlt` used when `dx == card_width && dy == card_height`.
    BitBlt {
        /// Blit width in pixels (`card_width`).
        width: i32,
        /// Blit height in pixels (`card_height`).
        height: i32,
    },
    /// Scaled `StretchBlt` used when `dx != card_width || dy != card_height`.
    StretchBlt {
        /// Destination width in pixels (`dx`).
        dest_width: i32,
        /// Destination height in pixels (`dy`).
        dest_height: i32,
        /// Source bitmap width in pixels (`card_width`).
        src_width: i32,
        /// Source bitmap height in pixels (`card_height`).
        src_height: i32,
    },
}

/// Bitmap draw step emitted by `cdtDrawExt` when `draw_flag` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlitPlan {
    /// Effective card index (`0..=CARD_MAX`) to select from `cardBitmaps`.
    pub card: i32,
    /// Destination X coordinate.
    pub x: i32,
    /// Destination Y coordinate.
    pub y: i32,
    /// Blit operation selected by `do_blt`.
    pub kind: BlitKind,
    /// Ternary raster operation code (`SRCCOPY`, `NOTSRCCOPY`, or `SRCAND`).
    pub raster_op: u32,
    /// Background color passed to `SetBkColor`.
    pub bk_color: u32,
    /// Five non-overlapping rectangles forming the rounded-corner clip region when
    /// `round_corners` is true, or `None` when unclipped.
    pub clip_rects: Option<[Rect; 5]>,
}

/// Complete deterministic GDI execution plan for `cdtDrawExt` / `cdtDraw`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawPlan {
    /// Resolved mode flags and effective card index.
    pub args: DrawArgs,
    /// Background erase operation executed before drawing, if `erase_flag` is set.
    pub erase: Option<ErasePlan>,
    /// Card bitmap blit operation, if `draw_flag` is set.
    pub blit: Option<BlitPlan>,
}

/// Computes the background erase rectangle used by `cdtDrawExt` (`cards.c` line 152):
/// `SetRect(&rect, x, y, x + cardWidth - 1, y + cardHeight - 1)`.
///
/// Wine intentionally uses `card_width` and `card_height` (rather than `dx` and `dy`)
/// with a `- 1` adjustment on the right and bottom edges. Wrapping arithmetic is used
/// so extreme `i32` coordinates cannot panic.
#[must_use]
pub const fn erase_rect(x: i32, y: i32, card_width: i32, card_height: i32) -> Rect {
    Rect {
        left: x,
        top: y,
        right: x.wrapping_add(card_width).wrapping_sub(1),
        bottom: y.wrapping_add(card_height).wrapping_sub(1),
    }
}

/// Computes the 5 rectangles unioned (`RGN_OR`) by `cdtDrawExt` (`cards.c` lines 177-186)
/// to clip a card's 4 corners when `round_corners` is true.
///
/// The rectangles are returned in the exact construction order used by Wine:
/// 1. Center band `(x, y + 2, x + dx, y + dy - 2)`
/// 2. Top edge `(x + 2, y, x + dx - 2, y + 1)`
/// 3. Upper-corner row `(x + 1, y + 1, x + dx - 1, y + 2)`
/// 4. Lower-corner row `(x + 1, y + dy - 2, x + dx - 1, y + dy - 1)`
/// 5. Bottom edge `(x + 2, y + dy - 1, x + dx - 2, y + dy)`
#[must_use]
pub const fn round_corner_clip_rects(x: i32, y: i32, dx: i32, dy: i32) -> [Rect; 5] {
    let x_end = x.wrapping_add(dx);
    let y_end = y.wrapping_add(dy);
    [
        Rect {
            left: x,
            top: y.wrapping_add(2),
            right: x_end,
            bottom: y_end.wrapping_sub(2),
        },
        Rect {
            left: x.wrapping_add(2),
            top: y,
            right: x_end.wrapping_sub(2),
            bottom: y.wrapping_add(1),
        },
        Rect {
            left: x.wrapping_add(1),
            top: y.wrapping_add(1),
            right: x_end.wrapping_sub(1),
            bottom: y.wrapping_add(2),
        },
        Rect {
            left: x.wrapping_add(1),
            top: y_end.wrapping_sub(2),
            right: x_end.wrapping_sub(1),
            bottom: y_end.wrapping_sub(1),
        },
        Rect {
            left: x.wrapping_add(2),
            top: y_end.wrapping_sub(1),
            right: x_end.wrapping_sub(2),
            bottom: y_end,
        },
    ]
}

/// Builds the full deterministic execution plan for `cdtDrawExt` (`cards.c` lines 97-204),
/// combining argument resolution (`resolve_draw_args`), optional background erase geometry,
/// rounded-corner clip region rectangles, and `do_blt` (`BitBlt` vs `StretchBlt`) selection.
///
/// # Errors
/// - `DrawError::InvalidCard` if `card < 0 || card > CARD_MAX`
/// - `DrawError::InvalidMode` if `mode` (after clearing `MODEFLAG_DONT_ROUND_CORNERS`) is not in `MODE_FACEUP..=MODE_DECKO`
#[must_use = "the returned DrawPlan carries validation errors and GDI operations"]
#[allow(clippy::too_many_arguments)] // Mirrors Win32 cdtDrawExt(x, y, dx, dy, card, mode, color) plus card dimensions.
pub fn plan_draw_ext(
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    card: i32,
    mode: i32,
    color: u32,
    card_width: i32,
    card_height: i32,
) -> Result<DrawPlan, DrawError> {
    let args = resolve_draw_args(card, mode, dx, dy, card_width, card_height)?;

    let erase = if args.erase_flag {
        Some(ErasePlan {
            rect: erase_rect(x, y, card_width, card_height),
            color,
        })
    } else {
        None
    };

    let blit = if args.draw_flag {
        let kind = if card_width == dx && card_height == dy {
            BlitKind::BitBlt {
                width: card_width,
                height: card_height,
            }
        } else {
            BlitKind::StretchBlt {
                dest_width: dx,
                dest_height: dy,
                src_width: card_width,
                src_height: card_height,
            }
        };
        let clip_rects = if args.round_corners {
            Some(round_corner_clip_rects(x, y, dx, dy))
        } else {
            None
        };
        Some(BlitPlan {
            card: args.card,
            x,
            y,
            kind,
            raster_op: args.raster_op,
            bk_color: color,
            clip_rects,
        })
    } else {
        None
    };

    Ok(DrawPlan { args, erase, blit })
}

/// Convenience wrapper matching `cdtDraw` semantics: calls [`plan_draw_ext`] with
/// `dx = card_width` and `dy = card_height`.
///
/// # Errors
/// - `DrawError::InvalidCard` if `card < 0 || card > CARD_MAX`
/// - `DrawError::InvalidMode` if `mode` (after clearing `MODEFLAG_DONT_ROUND_CORNERS`) is not in `MODE_FACEUP..=MODE_DECKO`
#[must_use = "the returned DrawPlan carries validation errors and GDI operations"]
pub fn plan_draw(
    x: i32,
    y: i32,
    card: i32,
    mode: i32,
    color: u32,
    card_width: i32,
    card_height: i32,
) -> Result<DrawPlan, DrawError> {
    plan_draw_ext(
        x,
        y,
        card_width,
        card_height,
        card,
        mode,
        color,
        card_width,
        card_height,
    )
}

/// Returns the suit bits from a card index, mirroring `SUIT_FROM_CARD` in `cards.h`.
pub const fn suit_from_card(card: i32) -> i32 {
    card & 3
}

/// Returns the face bits from a card index, mirroring `FACE_FROM_CARD` in `cards.h`.
pub const fn face_from_card(card: i32) -> i32 {
    card >> 2
}

/// Stub for `cdtAnimate`. Wine returns FALSE with a FIXME comment.
/// This is a portable stub matching Wine's cards.dll behavior.
#[must_use]
pub fn cdt_animate() -> bool {
    false
}

/// Frees resources reserved by cdtInit.
/// In the portable port, this is a no-op since GDI bitmaps are not loaded.
#[must_use]
pub fn cdt_term() -> InitPlan {
    // In a full implementation, this would delete GDI bitmaps.
    // For now, return an empty InitPlan.
    InitPlan {
        loaded_cards: Vec::new(),
        cleanup_cards: Vec::new(),
        success: true,
    }
}

/// Deterministic bitmap-loading outcome for `cdtInit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitPlan {
    /// Bitmap indices loaded before initialization completed or failed.
    pub loaded_cards: Vec<i32>,
    /// Bitmap indices to delete if a load failed. `cdtTerm` visits all slots,
    /// but only the successfully loaded slots contain handles to delete.
    pub cleanup_cards: Vec<i32>,
    /// Whether `cdtInit` would return `TRUE`.
    pub success: bool,
}

/// Plans the deterministic bitmap-loading sequence from `cdtInit` (`cards.c` lines 54-70).
///
/// Wine initializes slots 0 through `CARD_MAX` in order and aborts immediately
/// on the first missing bitmap. On failure it calls `cdtTerm`, which releases
/// each previously loaded bitmap and resets every slot. `first_missing` gives
/// the index of the first bitmap that fails to load; `None` models all loads
/// succeeding.
#[must_use]
pub fn plan_init(first_missing: Option<i32>) -> InitPlan {
    let loaded_end = match first_missing {
        Some(index) if (0..=CARD_MAX).contains(&index) => index - 1,
        _ => CARD_MAX,
    };
    let loaded_cards: Vec<_> = (0..=loaded_end).collect();
    let failed = first_missing.is_some_and(|index| (0..=CARD_MAX).contains(&index));
    InitPlan {
        cleanup_cards: if failed {
            loaded_cards.clone()
        } else {
            Vec::new()
        },
        loaded_cards,
        success: !failed,
    }
}

/// Formats deterministic observations for the `cards.c` Wine probe.
///
/// The card-index values are computed using [`suit_from_card`] and [`face_from_card`];
/// the two validation results correspond to the early returns in `cdtDrawExt`.
pub fn oracle_expected_output() -> String {
    let mut lines = Vec::new();
    for card in [0, 3, 4, 51] {
        lines.push(format!(
            "card_{card}=suit={},face={}",
            suit_from_card(card),
            face_from_card(card)
        ));
    }
    lines.push(format!(
        "invalid_card={}",
        u8::from(resolve_draw_args(-1, MODE_FACEUP, 71, 96, 71, 96).is_ok())
    ));
    lines.push(format!(
        "invalid_mode={}",
        u8::from(resolve_draw_args(0, 8, 71, 96, 71, 96).is_ok())
    ));
    lines.join("\n")
}
