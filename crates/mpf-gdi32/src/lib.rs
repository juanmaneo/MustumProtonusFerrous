//! gdi32 subset, mirroring `dlls/gdi32/` in reference Wine — headless:
//! device contexts and GDI objects are in-memory records with fixed
//! device metrics until a real graphics driver (dxvk companion) lands.

use mpf_ntdll::object::ObjectManager;
use std::collections::HashMap;
use std::sync::Mutex;

/// Device context handle (0 = NULL/screen DC base).
pub type Hdc = u64;

/// GetDeviceCaps indices we answer.
pub const HORZRES: i32 = 8;
pub const VERTRES: i32 = 10;
pub const BITSPIXEL: i32 = 12;
pub const LOGPIXELSX: i32 = 88;
pub const LOGPIXELSY: i32 = 90;

/// GetObjectType results we answer.
pub const OBJ_PEN: u32 = 1;
pub const OBJ_BRUSH: u32 = 2;
pub const OBJ_FONT: u32 = 6;
pub const OBJ_BITMAP: u32 = 7;
pub const OBJ_MEMDC: u32 = 10;

pub const PS_SOLID: i32 = 0;
pub const PS_INSIDEFRAME: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GdiObjectKind {
    Bitmap,
    Brush,
    Pen,
    Font,
}

#[derive(Debug, Clone)]
struct GdiObject {
    kind: GdiObjectKind,
    width: i32,
    height: i32,
    bpp: i32,
    pen_style: i32,
}

impl GdiObject {
    fn new(kind: GdiObjectKind) -> Self {
        Self {
            kind,
            width: 0,
            height: 0,
            bpp: 0,
            pen_style: PS_SOLID,
        }
    }
}

const DC_TAG: u32 = 10;
const BITMAP_TAG: u32 = 11;
const PEN_TAG: u32 = 12;
const BRUSH_TAG: u32 = 13;

struct GdiState {
    om: ObjectManager,
    dcs: HashMap<Hdc, Hdc>, // dc -> selected object (0 = none)
    objects: HashMap<Hdc, GdiObject>,
    default_bitmap: Option<Hdc>,
}

impl GdiState {
    fn insert_object(&mut self, tag: u32, obj: GdiObject) -> Hdc {
        let h = self.om.allocate_handle(tag);
        self.objects.insert(h, obj);
        h
    }
}

static STATE: Mutex<Option<GdiState>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut GdiState) -> R) -> R {
    let mut guard = STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(guard.get_or_insert(GdiState {
        om: ObjectManager::new(),
        dcs: HashMap::new(),
        objects: HashMap::new(),
        default_bitmap: None,
    }))
}

/// GetDeviceCaps: fixed headless metrics (1920x1080x32 @ 96 DPI).
pub fn get_device_caps(_hdc: Hdc, index: i32) -> i32 {
    match index {
        HORZRES => 1920,
        VERTRES => 1080,
        BITSPIXEL => 32,
        LOGPIXELSX | LOGPIXELSY => 96,
        _ => 0,
    }
}

/// CreateCompatibleDC: returns a new memory DC handle.
pub fn create_compatible_dc(_hdc: Hdc) -> Hdc {
    with_state(|st| {
        let h = st.om.allocate_handle(DC_TAG);
        st.dcs.insert(h, 0);
        h
    })
}

/// CreateBitmap: creates an in-memory bitmap object, returns its handle.
/// Zero width or height returns the shared 1x1 monochrome default bitmap.
pub fn create_bitmap(width: i32, height: i32, bpp: i32) -> Hdc {
    if width == 0 || height == 0 {
        return with_state(|st| {
            if let Some(handle) = st.default_bitmap {
                return handle;
            }
            let handle = st.insert_object(
                BITMAP_TAG,
                GdiObject {
                    width: 1,
                    height: 1,
                    bpp: 1,
                    ..GdiObject::new(GdiObjectKind::Bitmap)
                },
            );
            st.default_bitmap = Some(handle);
            handle
        });
    }
    if width < 0 || height < 0 || bpp <= 0 {
        return 0;
    }
    with_state(|st| {
        st.insert_object(
            BITMAP_TAG,
            GdiObject {
                width,
                height,
                bpp,
                ..GdiObject::new(GdiObjectKind::Bitmap)
            },
        )
    })
}

/// CreatePen: styles outside `PS_SOLID..=PS_INSIDEFRAME` fall back to `PS_SOLID`.
pub fn create_pen(style: i32, _width: i32, _color: u32) -> Hdc {
    let pen_style = if (PS_SOLID..=PS_INSIDEFRAME).contains(&style) {
        style
    } else {
        PS_SOLID
    };
    with_state(|st| {
        st.insert_object(
            PEN_TAG,
            GdiObject {
                pen_style,
                ..GdiObject::new(GdiObjectKind::Pen)
            },
        )
    })
}

/// CreateSolidBrush: always succeeds.
pub fn create_solid_brush(_color: u32) -> Hdc {
    with_state(|st| st.insert_object(BRUSH_TAG, GdiObject::new(GdiObjectKind::Brush)))
}

/// GetObjectType: `OBJ_*` type of a DC or GDI object, `None` for invalid handles.
pub fn get_object_type(handle: Hdc) -> Option<u32> {
    with_state(|st| {
        if st.dcs.contains_key(&handle) {
            return Some(OBJ_MEMDC);
        }
        st.objects.get(&handle).map(|o| match o.kind {
            GdiObjectKind::Bitmap => OBJ_BITMAP,
            GdiObjectKind::Brush => OBJ_BRUSH,
            GdiObjectKind::Pen => OBJ_PEN,
            GdiObjectKind::Font => OBJ_FONT,
        })
    })
}

/// Pen style of a pen object, `None` for any other handle.
pub fn pen_style(handle: Hdc) -> Option<i32> {
    with_state(|st| {
        st.objects
            .get(&handle)
            .filter(|o| o.kind == GdiObjectKind::Pen)
            .map(|o| o.pen_style)
    })
}

/// SelectObject: selects `obj` into `dc`, returns the previous selection, or
/// 0 if either handle is invalid.
pub fn select_object(dc: Hdc, obj: Hdc) -> Hdc {
    with_state(|st| {
        if !st.objects.contains_key(&obj) {
            return 0;
        }
        match st.dcs.get_mut(&dc) {
            Some(selected) => std::mem::replace(selected, obj),
            None => 0,
        }
    })
}

/// DeleteObject: deletes a GDI object; true on success.
pub fn delete_object(obj: Hdc) -> bool {
    with_state(|st| {
        if st.default_bitmap == Some(obj) {
            return false;
        }
        match st.objects.remove(&obj) {
            Some(_) => {
                st.om.close_handle(obj);
                true
            }
            None => false,
        }
    })
}

/// Queries a GDI object's kind and bitmap geometry (width/height/bpp are 0
/// for non-bitmaps).
pub fn object_info(obj: Hdc) -> Option<(GdiObjectKind, i32, i32, i32)> {
    with_state(|st| {
        st.objects
            .get(&obj)
            .map(|o| (o.kind, o.width, o.height, o.bpp))
    })
}

/// DeleteDC.
pub fn delete_dc(dc: Hdc) -> bool {
    with_state(|st| match st.dcs.remove(&dc) {
        Some(_) => {
            st.om.close_handle(dc);
            true
        }
        None => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_caps_fixed_metrics() {
        assert_eq!(get_device_caps(0, HORZRES), 1920);
        assert_eq!(get_device_caps(0, VERTRES), 1080);
        assert_eq!(get_device_caps(0, BITSPIXEL), 32);
        assert_eq!(get_device_caps(0, LOGPIXELSX), 96);
        assert_eq!(get_device_caps(0, LOGPIXELSY), 96);
        assert_eq!(get_device_caps(0, 9999), 0);
    }

    #[test]
    fn dc_and_object_lifecycle() {
        let dc = create_compatible_dc(0);
        assert_ne!(dc, 0);
        let bmp = create_bitmap(64, 64, 32);
        assert_ne!(bmp, 0);
        assert_eq!(select_object(dc, bmp), 0);
        let replacement = create_bitmap(8, 8, 32);
        assert_eq!(select_object(dc, replacement), bmp);
        assert!(delete_object(bmp));
        assert!(delete_object(replacement));
        assert!(!delete_object(bmp));
        assert!(delete_dc(dc));
        assert!(!delete_dc(dc));
        assert_eq!(select_object(9999, bmp), 0);
    }

    #[test]
    fn select_object_rejects_invalid_handles_without_changing_selection() {
        let dc = create_compatible_dc(0);
        let first = create_bitmap(2, 2, 32);
        let second = create_bitmap(3, 3, 32);

        assert_eq!(select_object(dc, first), 0);
        assert_eq!(select_object(dc, 0), 0);
        assert_eq!(select_object(dc, 0x1234), 0);
        assert_eq!(select_object(0x5678, second), 0);
        assert_eq!(select_object(dc, second), first);

        assert!(delete_dc(dc));
        assert!(delete_object(first));
        assert!(delete_object(second));
    }

    #[test]
    fn object_info_reports_geometry() {
        let bmp = create_bitmap(32, 16, 24);
        assert_eq!(object_info(bmp), Some((GdiObjectKind::Bitmap, 32, 16, 24)));
        assert_eq!(object_info(9999), None);
        assert!(delete_object(bmp));
    }

    #[test]
    fn zero_sized_bitmap_returns_shared_default_bitmap() {
        let zero_width = create_bitmap(0, 10, 32);
        let zero_height = create_bitmap(10, 0, 32);

        assert_ne!(zero_width, 0);
        assert_eq!(zero_height, zero_width);
        assert_eq!(
            object_info(zero_width),
            Some((GdiObjectKind::Bitmap, 1, 1, 1))
        );
        assert_eq!(get_object_type(zero_width), Some(OBJ_BITMAP));
        assert!(!delete_object(zero_width));
        assert_eq!(
            object_info(zero_width),
            Some((GdiObjectKind::Bitmap, 1, 1, 1))
        );
    }

    #[test]
    fn invalid_bitmap_params_fail() {
        assert_eq!(create_bitmap(-1, 10, 32), 0);
        assert_eq!(create_bitmap(10, -1, 32), 0);
        assert_eq!(create_bitmap(10, 10, 0), 0);
    }

    #[test]
    fn get_object_type_maps_gdi_kinds() {
        let dc = create_compatible_dc(0);
        let bmp = create_bitmap(4, 4, 32);
        let pen = create_pen(PS_SOLID, 1, 0);
        let brush = create_solid_brush(0x0000ff00);

        assert_eq!(get_object_type(dc), Some(OBJ_MEMDC));
        assert_eq!(get_object_type(bmp), Some(OBJ_BITMAP));
        assert_eq!(get_object_type(pen), Some(OBJ_PEN));
        assert_eq!(get_object_type(brush), Some(OBJ_BRUSH));
        assert_eq!(get_object_type(0), None);
        assert_eq!(get_object_type(0x9999), None);

        assert!(delete_object(bmp));
        assert!(delete_object(pen));
        assert!(delete_object(brush));
        assert!(delete_dc(dc));
    }

    #[test]
    fn create_pen_keeps_in_range_style_and_defaults_out_of_range() {
        let inside = create_pen(PS_INSIDEFRAME, 1, 0);
        let negative = create_pen(-1, 1, 0);
        let past_inside = create_pen(PS_INSIDEFRAME + 1, 1, 0);

        assert_eq!(pen_style(inside), Some(PS_INSIDEFRAME));
        assert_eq!(pen_style(negative), Some(PS_SOLID));
        assert_eq!(pen_style(past_inside), Some(PS_SOLID));
        assert_eq!(pen_style(create_bitmap(2, 2, 32)), None);

        assert!(delete_object(inside));
        assert!(delete_object(negative));
        assert!(delete_object(past_inside));
    }

    #[test]
    fn deleted_pen_and_brush_are_no_longer_typed() {
        let pen = create_pen(PS_SOLID, 2, 0x00ff0000);
        let brush = create_solid_brush(0x000000ff);

        assert!(delete_object(pen));
        assert!(delete_object(brush));
        assert_eq!(get_object_type(pen), None);
        assert_eq!(get_object_type(brush), None);
        assert_eq!(pen_style(pen), None);
    }
}
