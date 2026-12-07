//! Stateful execution model for the `cards.dll` exports that use resources and GDI.

use crate::{plan_draw_ext, BlitPlan, CardsError, Rect, CARD_MAX};

/// Card bitmap dimensions, initially zero as in Wine's static globals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardSize {
    /// Bitmap width in pixels.
    pub width: i32,
    /// Bitmap height in pixels.
    pub height: i32,
}

/// Host operations needed to execute the `cards.dll` resource and GDI behavior.
///
/// Implementations map these safe operations to the host platform's bitmap and
/// drawing APIs. Return values that Wine ignores are intentionally represented
/// by methods without a result; resource creation and bitmap selection preserve
/// the success checks made by the original DLL.
pub trait CardsBackend {
    /// Host bitmap handle type. Native GDI handles are copyable values.
    type Bitmap: Copy;
    /// Host device-context handle type, for both the destination and memory DC.
    type DeviceContext: Copy;
    /// Host brush handle type.
    type Brush: Copy;
    /// Host saved clip-region handle type.
    type ClipRegion: Copy;

    /// Loads a bitmap resource by its integer resource identifier.
    fn load_bitmap(&mut self, resource_id: i32) -> Option<Self::Bitmap>;

    /// Reads the dimensions from a successfully loaded bitmap zero.
    ///
    /// Wine ignores `GetObjectA`'s return value, so this operation is infallible
    /// in the portable contract.
    fn bitmap_dimensions(&mut self, bitmap: Self::Bitmap) -> CardSize;

    /// Deletes a bitmap loaded by [`CardsBackend::load_bitmap`].
    fn delete_bitmap(&mut self, bitmap: Self::Bitmap);

    /// Creates a compatible memory device context for `target`.
    fn create_compatible_dc(&mut self, target: Self::DeviceContext) -> Option<Self::DeviceContext>;

    /// Creates a solid brush, or returns `None` if the host call fails.
    fn create_solid_brush(&mut self, color: u32) -> Option<Self::Brush>;

    /// Fills `rect` with `brush`; Wine ignores the `FillRect` result.
    ///
    /// `None` is passed through when `CreateSolidBrush` fails, matching Wine's
    /// unchecked call sequence.
    fn fill_rect(&mut self, target: Self::DeviceContext, rect: Rect, brush: Option<Self::Brush>);

    /// Selects `bitmap` into the memory device context.
    fn select_bitmap(&mut self, memory_dc: Self::DeviceContext, bitmap: Self::Bitmap) -> bool;

    /// Sets the destination device context's background color. Wine ignores
    /// the `SetBkColor` result.
    fn set_background_color(&mut self, target: Self::DeviceContext, color: u32);

    /// Saves the destination's current clip region, if one exists.
    fn save_clip_region(&mut self, target: Self::DeviceContext) -> Option<Self::ClipRegion>;

    /// Applies the five rectangles that form the rounded-corner clip region.
    ///
    /// Wine ignores all region creation and selection results.
    fn apply_clip_region(&mut self, target: Self::DeviceContext, rectangles: [Rect; 5]);

    /// Restores the saved clip region, or clears clipping when `saved` is `None`.
    /// Implementations also release a saved region when one was provided.
    fn restore_clip_region(&mut self, target: Self::DeviceContext, saved: Option<Self::ClipRegion>);

    /// Performs the selected `BitBlt` or `StretchBlt`; Wine ignores its result.
    fn blit(&mut self, target: Self::DeviceContext, memory_dc: Self::DeviceContext, plan: BlitPlan);

    /// Deletes a memory device context. Wine ignores the `DeleteDC` result.
    fn delete_dc(&mut self, memory_dc: Self::DeviceContext);
}

/// Stateful portable model of the `cdtInit`, `cdtTerm`, `cdtDrawExt`, and
/// `cdtDraw` exports.
///
/// The bitmap handle type is selected by the [`CardsBackend`] used by the host.
#[derive(Debug)]
pub struct CardsLibrary<Bitmap: Copy> {
    bitmaps: [Option<Bitmap>; (CARD_MAX + 1) as usize],
    card_size: CardSize,
}

impl<Bitmap: Copy> Default for CardsLibrary<Bitmap> {
    fn default() -> Self {
        Self {
            bitmaps: [None; (CARD_MAX + 1) as usize],
            card_size: CardSize::default(),
        }
    }
}

impl<Bitmap: Copy> CardsLibrary<Bitmap> {
    /// Creates an uninitialized card library with zero dimensions.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the dimensions established by the last successful `cdtInit`.
    ///
    /// Dimensions remain unchanged after `cdtTerm`, matching Wine's globals.
    #[must_use]
    pub const fn card_size(&self) -> CardSize {
        self.card_size
    }

    /// Loads all bitmap resources in index order, then reads card zero's size.
    ///
    /// On the first missing resource, already-loaded bitmaps are deleted in
    /// index order and the error identifies the failed resource. As in Wine,
    /// the size is changed only after every bitmap has loaded.
    ///
    /// # Errors
    /// Returns [`CardsError::BitmapResourceUnavailable`] when a resource from
    /// `0..=CARD_MAX` cannot be loaded.
    pub fn cdt_init<Backend>(&mut self, backend: &mut Backend) -> Result<CardSize, CardsError>
    where
        Backend: CardsBackend<Bitmap = Bitmap>,
    {
        // Wine zeroes the global slots at the start of cdtInit, without first deleting old handles.
        self.bitmaps.fill(None);

        let Some(first_bitmap) = backend.load_bitmap(0) else {
            self.cdt_term(backend);
            return Err(CardsError::BitmapResourceUnavailable { resource_id: 0 });
        };
        self.bitmaps[0] = Some(first_bitmap);

        for resource_id in 1..=CARD_MAX {
            let slot = resource_id as usize;
            let Some(bitmap) = backend.load_bitmap(resource_id) else {
                self.cdt_term(backend);
                return Err(CardsError::BitmapResourceUnavailable { resource_id });
            };
            self.bitmaps[slot] = Some(bitmap);
        }

        self.card_size = backend.bitmap_dimensions(first_bitmap);
        Ok(self.card_size)
    }

    /// Deletes all currently loaded bitmaps in index order.
    ///
    /// Like Wine's `cdtTerm`, this leaves the remembered card dimensions intact.
    pub fn cdt_term<Backend>(&mut self, backend: &mut Backend)
    where
        Backend: CardsBackend<Bitmap = Bitmap>,
    {
        for slot in &mut self.bitmaps {
            if let Some(bitmap) = slot.take() {
                backend.delete_bitmap(bitmap);
            }
        }
    }

    /// Executes `cdtDrawExt` through the host backend.
    ///
    /// GDI result values Wine ignores remain ignored. A missing card bitmap
    /// returns before deleting the newly created memory DC, preserving the
    /// original early-return behavior.
    ///
    /// # Errors
    /// Returns [`CardsError::InvalidCard`] or [`CardsError::InvalidMode`] for
    /// invalid arguments, [`CardsError::CompatibleDcCreationFailed`] if the
    /// memory DC cannot be created, [`CardsError::BitmapNotLoaded`] if the
    /// selected card has no loaded bitmap, or [`CardsError::BitmapSelectionFailed`]
    /// if selecting that bitmap fails.
    #[allow(clippy::too_many_arguments)] // Mirrors cdtDrawExt's native arguments and the backend dependency.
    pub fn cdt_draw_ext<Backend>(
        &self,
        backend: &mut Backend,
        target: Backend::DeviceContext,
        x: i32,
        y: i32,
        dx: i32,
        dy: i32,
        card: i32,
        mode: i32,
        color: u32,
    ) -> Result<(), CardsError>
    where
        Backend: CardsBackend<Bitmap = Bitmap>,
    {
        let draw_plan = plan_draw_ext(
            x,
            y,
            dx,
            dy,
            card,
            mode,
            color,
            self.card_size.width,
            self.card_size.height,
        )?;
        let memory_dc = backend
            .create_compatible_dc(target)
            .ok_or(CardsError::CompatibleDcCreationFailed)?;

        if let Some(erase) = draw_plan.erase {
            let brush = backend.create_solid_brush(erase.color);
            backend.fill_rect(target, erase.rect, brush);
        }

        if let Some(blit) = draw_plan.blit {
            let bitmap = self
                .bitmaps
                .get(blit.card as usize)
                .copied()
                .flatten()
                .ok_or(CardsError::BitmapNotLoaded { card: blit.card })?;
            if !backend.select_bitmap(memory_dc, bitmap) {
                backend.delete_dc(memory_dc);
                return Err(CardsError::BitmapSelectionFailed { card: blit.card });
            }

            backend.set_background_color(target, blit.bk_color);
            if let Some(rectangles) = blit.clip_rects {
                let saved_clip = backend.save_clip_region(target);
                backend.apply_clip_region(target, rectangles);
                backend.blit(target, memory_dc, blit);
                backend.restore_clip_region(target, saved_clip);
            } else {
                backend.blit(target, memory_dc, blit);
            }
        }

        backend.delete_dc(memory_dc);
        Ok(())
    }

    /// Executes `cdtDraw` at the dimensions established by `cdtInit`.
    ///
    /// # Errors
    /// Returns the same errors as [`CardsLibrary::cdt_draw_ext`].
    #[allow(clippy::too_many_arguments)] // Mirrors cdtDraw's native arguments and the backend dependency.
    pub fn cdt_draw<Backend>(
        &self,
        backend: &mut Backend,
        target: Backend::DeviceContext,
        x: i32,
        y: i32,
        card: i32,
        mode: i32,
        color: u32,
    ) -> Result<(), CardsError>
    where
        Backend: CardsBackend<Bitmap = Bitmap>,
    {
        self.cdt_draw_ext(
            backend,
            target,
            x,
            y,
            self.card_size.width,
            self.card_size.height,
            card,
            mode,
            color,
        )
    }
}
