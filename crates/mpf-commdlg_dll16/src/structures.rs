//! Fixed-width structure conversions used while adapting Win32 dialog hooks to Win16 hooks.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point16 {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point32 {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect16 {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect32 {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl From<Rect16> for Rect32 {
    fn from(value: Rect16) -> Self {
        Self {
            left: i32::from(value.left),
            top: i32::from(value.top),
            right: i32::from(value.right),
            bottom: i32::from(value.bottom),
        }
    }
}

impl From<Rect32> for Rect16 {
    fn from(value: Rect32) -> Self {
        Self {
            left: low_word_as_i16(value.left),
            top: low_word_as_i16(value.top),
            right: low_word_as_i16(value.right),
            bottom: low_word_as_i16(value.bottom),
        }
    }
}

/// The point fields copied by `MINMAXINFO16to32` / `MINMAXINFO32to16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinMaxInfo16 {
    pub reserved: Point16,
    pub max_size: Point16,
    pub max_position: Point16,
    pub min_track_size: Point16,
    pub max_track_size: Point16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinMaxInfo32 {
    pub reserved: Point32,
    pub max_size: Point32,
    pub max_position: Point32,
    pub min_track_size: Point32,
    pub max_track_size: Point32,
}

impl From<MinMaxInfo16> for MinMaxInfo32 {
    fn from(value: MinMaxInfo16) -> Self {
        Self {
            reserved: point16_to_32(value.reserved),
            max_size: point16_to_32(value.max_size),
            max_position: point16_to_32(value.max_position),
            min_track_size: point16_to_32(value.min_track_size),
            max_track_size: point16_to_32(value.max_track_size),
        }
    }
}

impl From<MinMaxInfo32> for MinMaxInfo16 {
    fn from(value: MinMaxInfo32) -> Self {
        Self {
            reserved: point32_to_16(value.reserved),
            max_size: point32_to_16(value.max_size),
            max_position: point32_to_16(value.max_position),
            min_track_size: point32_to_16(value.min_track_size),
            max_track_size: point32_to_16(value.max_track_size),
        }
    }
}

fn point16_to_32(value: Point16) -> Point32 {
    Point32 {
        x: i32::from(value.x),
        y: i32::from(value.y),
    }
}

fn point32_to_16(value: Point32) -> Point16 {
    Point16 {
        x: low_word_as_i16(value.x),
        y: low_word_as_i16(value.y),
    }
}

fn low_word_as_i16(value: i32) -> i16 {
    let bytes = value.to_ne_bytes();
    let low_word = u16::from_ne_bytes([bytes[0], bytes[1]]);
    i16::from_ne_bytes(low_word.to_ne_bytes())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowPos16 {
    pub hwnd: u16,
    pub hwnd_insert_after: u16,
    pub x: i16,
    pub y: i16,
    pub cx: i16,
    pub cy: i16,
    pub flags: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowPos32 {
    pub hwnd: u32,
    pub hwnd_insert_after: u32,
    pub x: i32,
    pub y: i32,
    pub cx: i32,
    pub cy: i32,
    pub flags: u32,
}

/// `WINDOWPOS32to16`. Callers supply Wine's real HWND mapping because a Win16 HWND is not just
/// the zero-extended numeric handle value.
pub fn window_pos_32_to_16(
    value: WindowPos32,
    mut hwnd_to_16: impl FnMut(u32) -> u16,
) -> WindowPos16 {
    WindowPos16 {
        hwnd: hwnd_to_16(value.hwnd),
        hwnd_insert_after: hwnd_to_16(value.hwnd_insert_after),
        x: value.x as i16,
        y: value.y as i16,
        cx: value.cx as i16,
        cy: value.cy as i16,
        flags: value.flags as u16,
    }
}

/// `WINDOWPOS16to32`. `HWND_TOPMOST` is the special Win16 `-1` insert-after value and bypasses
/// normal handle mapping in Wine's source.
pub fn window_pos_16_to_32(
    value: WindowPos16,
    mut hwnd_to_32: impl FnMut(u16) -> u32,
) -> WindowPos32 {
    WindowPos32 {
        hwnd: hwnd_to_32(value.hwnd),
        hwnd_insert_after: if value.hwnd_insert_after == u16::MAX {
            u32::MAX
        } else {
            hwnd_to_32(value.hwnd_insert_after)
        },
        x: i32::from(value.x),
        y: i32::from(value.y),
        cx: i32::from(value.cx),
        cy: i32::from(value.cy),
        flags: u32::from(value.flags),
    }
}
