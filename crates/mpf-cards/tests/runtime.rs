//! Public-API conformance cases for the resource and GDI behavior in cards.dll.

use mpf_cards::{
    cdt_animate, round_corner_clip_rects, BlitKind, BlitPlan, CardSize, CardsBackend, CardsError,
    CardsLibrary, Rect, CARD_MAX, MODE_FACEUP, MODE_GHOST, MODE_REMOVE, SRCCOPY,
};

#[derive(Debug, PartialEq, Eq)]
enum Event {
    LoadBitmap(i32),
    BitmapDimensions(i32),
    DeleteBitmap(i32),
    CreateCompatibleDc(i32),
    CreateSolidBrush(u32),
    FillRect(Rect, Option<i32>),
    SelectBitmap(i32, i32),
    SetBackgroundColor(i32, u32),
    SaveClipRegion(i32),
    ApplyClipRegion([Rect; 5]),
    RestoreClipRegion(i32, Option<i32>),
    Blit(i32, i32, BlitPlan),
    DeleteDc(i32),
}

#[derive(Debug, Default)]
struct FakeBackend {
    dimensions: CardSize,
    missing_resource: Option<i32>,
    bitmap_handle_offset: i32,
    fail_dc_creation: bool,
    fail_brush_creation: bool,
    fail_bitmap_selection: bool,
    saved_clip_region: Option<i32>,
    events: Vec<Event>,
}

impl CardsBackend for FakeBackend {
    type Bitmap = i32;
    type DeviceContext = i32;
    type Brush = i32;
    type ClipRegion = i32;

    fn load_bitmap(&mut self, resource_id: i32) -> Option<Self::Bitmap> {
        self.events.push(Event::LoadBitmap(resource_id));
        if self.missing_resource == Some(resource_id) {
            None
        } else {
            Some(resource_id + 100 + self.bitmap_handle_offset)
        }
    }

    fn bitmap_dimensions(&mut self, bitmap: Self::Bitmap) -> CardSize {
        self.events.push(Event::BitmapDimensions(bitmap));
        self.dimensions
    }

    fn delete_bitmap(&mut self, bitmap: Self::Bitmap) {
        self.events.push(Event::DeleteBitmap(bitmap));
    }

    fn create_compatible_dc(&mut self, target: Self::DeviceContext) -> Option<Self::DeviceContext> {
        self.events.push(Event::CreateCompatibleDc(target));
        if self.fail_dc_creation {
            None
        } else {
            Some(target + 1000)
        }
    }

    fn create_solid_brush(&mut self, color: u32) -> Option<Self::Brush> {
        self.events.push(Event::CreateSolidBrush(color));
        if self.fail_brush_creation {
            None
        } else {
            Some(3000)
        }
    }

    fn fill_rect(&mut self, _target: Self::DeviceContext, rect: Rect, brush: Option<Self::Brush>) {
        self.events.push(Event::FillRect(rect, brush));
    }

    fn select_bitmap(&mut self, memory_dc: Self::DeviceContext, bitmap: Self::Bitmap) -> bool {
        self.events.push(Event::SelectBitmap(memory_dc, bitmap));
        !self.fail_bitmap_selection
    }

    fn set_background_color(&mut self, target: Self::DeviceContext, color: u32) {
        self.events.push(Event::SetBackgroundColor(target, color));
    }

    fn save_clip_region(&mut self, target: Self::DeviceContext) -> Option<Self::ClipRegion> {
        self.events.push(Event::SaveClipRegion(target));
        self.saved_clip_region
    }

    fn apply_clip_region(&mut self, _target: Self::DeviceContext, rectangles: [Rect; 5]) {
        self.events.push(Event::ApplyClipRegion(rectangles));
    }

    fn restore_clip_region(
        &mut self,
        target: Self::DeviceContext,
        saved: Option<Self::ClipRegion>,
    ) {
        self.events.push(Event::RestoreClipRegion(target, saved));
    }

    fn blit(
        &mut self,
        target: Self::DeviceContext,
        memory_dc: Self::DeviceContext,
        plan: BlitPlan,
    ) {
        self.events.push(Event::Blit(target, memory_dc, plan));
    }

    fn delete_dc(&mut self, memory_dc: Self::DeviceContext) {
        self.events.push(Event::DeleteDc(memory_dc));
    }
}

fn initialized_library() -> (CardsLibrary<i32>, FakeBackend) {
    let mut backend = FakeBackend {
        dimensions: CardSize {
            width: 71,
            height: 96,
        },
        ..FakeBackend::default()
    };
    let mut library = CardsLibrary::new();
    library
        .cdt_init(&mut backend)
        .expect("all card resources should initialize");
    backend.events.clear();
    (library, backend)
}

#[test]
fn cdt_init_loads_all_resources_then_gets_size_and_term_releases_them_in_order() {
    let mut backend = FakeBackend {
        dimensions: CardSize {
            width: 71,
            height: 96,
        },
        ..FakeBackend::default()
    };
    let mut library = CardsLibrary::new();

    let size = library
        .cdt_init(&mut backend)
        .expect("all card resources should initialize");

    assert_eq!(
        size, backend.dimensions,
        "init should return bitmap zero size"
    );
    assert_eq!(
        library.card_size(),
        size,
        "init should retain bitmap dimensions"
    );
    let loaded: Vec<_> = backend
        .events
        .iter()
        .filter_map(|event| match event {
            Event::LoadBitmap(resource_id) => Some(*resource_id),
            _ => None,
        })
        .collect();
    assert_eq!(
        loaded,
        (0..=CARD_MAX).collect::<Vec<_>>(),
        "init should load resource IDs 0 through CARD_MAX in order"
    );
    assert_eq!(
        backend.events.last(),
        Some(&Event::BitmapDimensions(100)),
        "init should query dimensions only after loading every resource"
    );

    backend.events.clear();
    library.cdt_term(&mut backend);
    let deleted: Vec<_> = backend
        .events
        .iter()
        .filter_map(|event| match event {
            Event::DeleteBitmap(bitmap) => Some(*bitmap),
            _ => None,
        })
        .collect();
    assert_eq!(
        deleted,
        (100..=100 + CARD_MAX).collect::<Vec<_>>(),
        "term should delete every loaded bitmap in slot order"
    );
    assert_eq!(
        library.card_size(),
        size,
        "term should preserve the initialized card dimensions"
    );
}

#[test]
fn cdt_init_reinitialization_overwrites_handles_without_precleaning_like_wine() {
    let (mut library, mut backend) = initialized_library();
    backend.events.clear();
    backend.bitmap_handle_offset = 1000;
    backend.dimensions = CardSize {
        width: 80,
        height: 110,
    };

    let size = library
        .cdt_init(&mut backend)
        .expect("reinitialization should load the complete resource set");

    assert_eq!(
        size, backend.dimensions,
        "reinit should refresh card dimensions"
    );
    assert_eq!(
        library.card_size(),
        size,
        "reinit should retain the new dimensions"
    );
    assert!(
        !backend
            .events
            .iter()
            .any(|event| matches!(event, Event::DeleteBitmap(_))),
        "Wine clears old bitmap slots without deleting their handles before loading again"
    );

    backend.events.clear();
    library.cdt_term(&mut backend);
    let deleted: Vec<_> = backend
        .events
        .iter()
        .filter_map(|event| match event {
            Event::DeleteBitmap(bitmap) => Some(*bitmap),
            _ => None,
        })
        .collect();
    assert_eq!(
        deleted,
        (1100..=1100 + CARD_MAX).collect::<Vec<_>>(),
        "term should delete only the replacement handles still stored in Wine's slots"
    );
}

#[test]
fn cdt_init_failure_cleans_every_previously_loaded_resource() {
    for missing_resource in [0, 17, CARD_MAX] {
        let mut backend = FakeBackend {
            missing_resource: Some(missing_resource),
            ..FakeBackend::default()
        };
        let mut library = CardsLibrary::new();

        let result = library.cdt_init(&mut backend);

        assert_eq!(
            result,
            Err(CardsError::BitmapResourceUnavailable {
                resource_id: missing_resource
            }),
            "init should report the first missing bitmap resource"
        );
        let loaded: Vec<_> = backend
            .events
            .iter()
            .filter_map(|event| match event {
                Event::LoadBitmap(resource_id) => Some(*resource_id),
                _ => None,
            })
            .collect();
        assert_eq!(
            loaded,
            (0..=missing_resource).collect::<Vec<_>>(),
            "init should stop at the first missing resource"
        );
        let deleted: Vec<_> = backend
            .events
            .iter()
            .filter_map(|event| match event {
                Event::DeleteBitmap(bitmap) => Some(*bitmap - 100),
                _ => None,
            })
            .collect();
        assert_eq!(
            deleted,
            (0..missing_resource).collect::<Vec<_>>(),
            "init failure should release only resources loaded before the failure"
        );
    }
}

#[test]
fn cdt_draw_ext_executes_rounded_blit_and_restores_the_saved_clip() {
    let (library, mut backend) = initialized_library();
    backend.saved_clip_region = Some(900);

    library
        .cdt_draw_ext(&mut backend, 1, 10, 20, 71, 96, 5, MODE_FACEUP, 0x0000_8000)
        .expect("valid face-up draw should succeed");

    assert_eq!(
        backend.events,
        vec![
            Event::CreateCompatibleDc(1),
            Event::SelectBitmap(1001, 105),
            Event::SetBackgroundColor(1, 0x0000_8000),
            Event::SaveClipRegion(1),
            Event::ApplyClipRegion(round_corner_clip_rects(10, 20, 71, 96)),
            Event::Blit(
                1,
                1001,
                BlitPlan {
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
                }
            ),
            Event::RestoreClipRegion(1, Some(900)),
            Event::DeleteDc(1001),
        ],
        "draw should select, clip, blit, restore clipping, and release the memory DC in order"
    );
}

#[test]
fn cdt_draw_ext_ghost_fills_even_if_brush_creation_fails() {
    let (library, mut backend) = initialized_library();
    backend.fail_brush_creation = true;

    library
        .cdt_draw_ext(
            &mut backend,
            2,
            10,
            20,
            100,
            130,
            3,
            MODE_GHOST,
            0x0000_ff00,
        )
        .expect("ghost draw should continue after the unchecked brush call");

    assert_eq!(
        backend.events,
        vec![
            Event::CreateCompatibleDc(2),
            Event::CreateSolidBrush(0x0000_ff00),
            Event::FillRect(
                Rect {
                    left: 10,
                    top: 20,
                    right: 80,
                    bottom: 115,
                },
                None,
            ),
            Event::SelectBitmap(1002, 152),
            Event::SetBackgroundColor(2, 0x0000_ff00),
            Event::Blit(
                2,
                1002,
                BlitPlan {
                    card: 52,
                    x: 10,
                    y: 20,
                    kind: BlitKind::StretchBlt {
                        dest_width: 100,
                        dest_height: 130,
                        src_width: 71,
                        src_height: 96,
                    },
                    raster_op: mpf_cards::SRCAND,
                    bk_color: 0x0000_ff00,
                    clip_rects: None,
                }
            ),
            Event::DeleteDc(1002),
        ],
        "ghost mode should erase before its stretched mask blit"
    );
}

#[test]
fn cdt_draw_uses_initialized_dimensions_and_restores_an_empty_clip() {
    let (library, mut backend) = initialized_library();

    library
        .cdt_draw(&mut backend, 6, 11, 13, 5, MODE_FACEUP, 0x0000_1234)
        .expect("cdtDraw should draw with the size returned by cdtInit");

    let clip_rectangles = round_corner_clip_rects(11, 13, 71, 96);
    let expected_plan = BlitPlan {
        card: 5,
        x: 11,
        y: 13,
        kind: BlitKind::BitBlt {
            width: 71,
            height: 96,
        },
        raster_op: SRCCOPY,
        bk_color: 0x0000_1234,
        clip_rects: Some(clip_rectangles),
    };
    assert_eq!(
        backend.events,
        vec![
            Event::CreateCompatibleDc(6),
            Event::SelectBitmap(1006, 105),
            Event::SetBackgroundColor(6, 0x0000_1234),
            Event::SaveClipRegion(6),
            Event::ApplyClipRegion(clip_rectangles),
            Event::Blit(6, 1006, expected_plan),
            Event::RestoreClipRegion(6, None),
            Event::DeleteDc(1006),
        ],
        "cdtDraw should use initialized dimensions and clear clipping when no clip was saved"
    );
}

#[test]
fn cdt_draw_remove_erases_without_selecting_or_blitting_a_bitmap() {
    let (library, mut backend) = initialized_library();

    library
        .cdt_draw(&mut backend, 3, 4, 6, 0, MODE_REMOVE, 0x0011_2233)
        .expect("remove mode should erase and succeed");

    assert_eq!(
        backend.events,
        vec![
            Event::CreateCompatibleDc(3),
            Event::CreateSolidBrush(0x0011_2233),
            Event::FillRect(
                Rect {
                    left: 4,
                    top: 6,
                    right: 74,
                    bottom: 101,
                },
                Some(3000),
            ),
            Event::DeleteDc(1003),
        ],
        "remove mode should erase only and always release its memory DC"
    );
}

#[test]
fn cdt_draw_ext_rejects_invalid_arguments_before_host_calls() {
    let (library, mut backend) = initialized_library();

    assert_eq!(
        library.cdt_draw_ext(&mut backend, 1, 0, 0, 71, 96, -1, MODE_FACEUP, 0),
        Err(CardsError::InvalidCard),
        "invalid card should fail"
    );
    assert_eq!(
        library.cdt_draw_ext(&mut backend, 1, 0, 0, 71, 96, 0, 8, 0),
        Err(CardsError::InvalidMode),
        "invalid mode should fail"
    );
    assert!(
        backend.events.is_empty(),
        "invalid arguments should not perform GDI operations"
    );
}

#[test]
fn cdt_draw_ext_reports_dc_creation_failure_without_followup_calls() {
    let (library, mut backend) = initialized_library();
    backend.fail_dc_creation = true;

    assert_eq!(
        library.cdt_draw_ext(&mut backend, 9, 0, 0, 71, 96, 0, MODE_FACEUP, 0),
        Err(CardsError::CompatibleDcCreationFailed),
        "failed memory DC creation should fail the draw"
    );
    assert_eq!(
        backend.events,
        vec![Event::CreateCompatibleDc(9)],
        "failed memory DC creation should stop before drawing"
    );
}

#[test]
fn cdt_draw_ext_reports_unloaded_bitmap_after_creating_memory_dc() {
    let library = CardsLibrary::<i32>::new();
    let mut backend = FakeBackend::default();

    assert_eq!(
        library.cdt_draw_ext(&mut backend, 4, 0, 0, 0, 0, 0, MODE_FACEUP, 0),
        Err(CardsError::BitmapNotLoaded { card: 0 }),
        "drawing without cdtInit should fail at the missing bitmap"
    );
    assert_eq!(
        backend.events,
        vec![Event::CreateCompatibleDc(4)],
        "Wine's missing-bitmap early return leaves the just-created DC allocated"
    );
}

#[test]
fn cdt_draw_ext_deletes_memory_dc_when_bitmap_selection_fails() {
    let (library, mut backend) = initialized_library();
    backend.fail_bitmap_selection = true;

    assert_eq!(
        library.cdt_draw_ext(&mut backend, 5, 0, 0, 71, 96, 0, MODE_FACEUP, 0),
        Err(CardsError::BitmapSelectionFailed { card: 0 }),
        "failed bitmap selection should fail the draw"
    );
    assert_eq!(
        backend.events,
        vec![
            Event::CreateCompatibleDc(5),
            Event::SelectBitmap(1005, 100),
            Event::DeleteDc(1005),
        ],
        "selection failure should delete the memory DC before returning"
    );
}

#[test]
fn animate_remains_wines_false_stub_and_errors_have_standard_metadata() {
    assert!(!cdt_animate(), "cdtAnimate should always return FALSE");
    assert_eq!(
        CardsError::InvalidMode.kind(),
        std::io::ErrorKind::InvalidInput,
        "invalid drawing arguments should be categorized as invalid input"
    );
    assert_eq!(
        CardsError::BitmapResourceUnavailable { resource_id: 2 }.kind(),
        std::io::ErrorKind::NotFound,
        "missing resources should be categorized as not found"
    );
    assert_eq!(
        CardsError::CompatibleDcCreationFailed.kind(),
        std::io::ErrorKind::Other,
        "host drawing failures should have the generic host-error category"
    );
    assert_eq!(
        CardsError::InvalidCard.raw_os_error(),
        None,
        "portable failures should not invent an operating-system error code"
    );
}
