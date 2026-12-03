//! `AVISTREAMINFO16` layout conversion from `dlls/avifile.dll16/main.c`.

/// Win16 `RECT16`, whose coordinates are signed 16-bit values.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect16 {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

/// Win32 `RECT`, whose coordinates are signed 32-bit values.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect32 {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Field-for-field model of Wine's local `AVISTREAMINFO16` declaration.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AviStreamInfo16 {
    pub fcc_type: u32,
    pub fcc_handler: u32,
    pub flags: u32,
    pub caps: u32,
    pub priority: u16,
    pub language: u16,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
    pub initial_frames: u32,
    pub suggested_buffer_size: u32,
    pub quality: u32,
    pub sample_size: u32,
    pub frame: Rect16,
    pub edit_count: u32,
    pub format_change_count: u32,
    pub name: [u8; 64],
}

impl Default for AviStreamInfo16 {
    fn default() -> Self {
        Self {
            fcc_type: 0,
            fcc_handler: 0,
            flags: 0,
            caps: 0,
            priority: 0,
            language: 0,
            scale: 0,
            rate: 0,
            start: 0,
            length: 0,
            initial_frames: 0,
            suggested_buffer_size: 0,
            quality: 0,
            sample_size: 0,
            frame: Rect16::default(),
            edit_count: 0,
            format_change_count: 0,
            name: [0; 64],
        }
    }
}

/// Field-for-field model of the Win32 `AVISTREAMINFOA` passed through by Wine.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AviStreamInfoA {
    pub fcc_type: u32,
    pub fcc_handler: u32,
    pub flags: u32,
    pub caps: u32,
    pub priority: u16,
    pub language: u16,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
    pub initial_frames: u32,
    pub suggested_buffer_size: u32,
    pub quality: u32,
    pub sample_size: u32,
    pub frame: Rect32,
    pub edit_count: u32,
    pub format_change_count: u32,
    pub name: [u8; 64],
}

impl Default for AviStreamInfoA {
    fn default() -> Self {
        Self {
            fcc_type: 0,
            fcc_handler: 0,
            flags: 0,
            caps: 0,
            priority: 0,
            language: 0,
            scale: 0,
            rate: 0,
            start: 0,
            length: 0,
            initial_frames: 0,
            suggested_buffer_size: 0,
            quality: 0,
            sample_size: 0,
            frame: Rect32::default(),
            edit_count: 0,
            format_change_count: 0,
            name: [0; 64],
        }
    }
}

/// `AVIERR_BADSIZE` (`MAKE_AVIERR(107)`) and `S_OK` as their raw HRESULT bits.
pub const AVIERR_BADSIZE: u32 = 0x8004_406b;
pub const S_OK: u32 = 0;

/// The `size < sizeof(AVISTREAMINFO16)` branch in `AVIStreamInfo16`.
///
/// C compares the signed `LONG` against an unsigned `sizeof`, so a negative size converts to a
/// large unsigned value and passes the guard. The port keeps that behavior instead of rejecting it.
pub fn stream_info_size_is_valid(size: i32) -> bool {
    size as u32 >= core::mem::size_of::<AviStreamInfo16>() as u32
}

/// Models the full wrapper logic of `AVIStreamInfo16` while delegating the underlying AVI call.
///
/// A null 16-bit output is forwarded unchanged with the caller's size. A non-null output is
/// rejected with `AVIERR_BADSIZE` when too small; otherwise Wine calls the ANSI API with its own
/// structure size and copies the converted result back only on success.
pub fn stream_info_16(
    size: i32,
    output: Option<&mut AviStreamInfo16>,
    call_ansi: impl FnOnce(Option<&mut AviStreamInfoA>, i32) -> u32,
) -> u32 {
    let Some(output) = output else {
        return call_ansi(None, size);
    };
    if !stream_info_size_is_valid(size) {
        return AVIERR_BADSIZE;
    }

    let mut info = AviStreamInfoA::default();
    let result = call_ansi(
        Some(&mut info),
        core::mem::size_of::<AviStreamInfoA>() as i32,
    );
    if (result as i32) >= 0 {
        *output = stream_info_a_to_16(&info);
    }
    result
}

/// Models `AVIFileCreateStream16`'s copy from the 16-bit structure to `AVISTREAMINFOA`.
///
/// Wine copies every scalar field, sign-extends the `RECT16` coordinates, and uses `strcpy` for the
/// name. `None` represents its explicit null-input passthrough to `AVIFileCreateStreamA`.
pub fn stream_info_16_to_a(info: Option<&AviStreamInfo16>) -> Option<AviStreamInfoA> {
    let info = info?;
    let mut result = AviStreamInfoA {
        fcc_type: info.fcc_type,
        fcc_handler: info.fcc_handler,
        flags: info.flags,
        caps: info.caps,
        priority: info.priority,
        language: info.language,
        scale: info.scale,
        rate: info.rate,
        start: info.start,
        length: info.length,
        initial_frames: info.initial_frames,
        suggested_buffer_size: info.suggested_buffer_size,
        quality: info.quality,
        sample_size: info.sample_size,
        frame: Rect32 {
            left: i32::from(info.frame.left),
            top: i32::from(info.frame.top),
            right: i32::from(info.frame.right),
            bottom: i32::from(info.frame.bottom),
        },
        edit_count: info.edit_count,
        format_change_count: info.format_change_count,
        name: [0; 64],
    };
    copy_c_name(&mut result.name, &info.name);
    Some(result)
}

/// Models `AVIFileCreateStream16`: a NULL input reaches `AVIFileCreateStreamA` as NULL, otherwise
/// the converted `AVISTREAMINFOA` is passed. The backend HRESULT is returned unchanged.
pub fn file_create_stream_16(
    info: Option<&AviStreamInfo16>,
    create_ansi: impl FnOnce(Option<&AviStreamInfoA>) -> u32,
) -> u32 {
    create_ansi(stream_info_16_to_a(info).as_ref())
}

/// Models the successful output branch of `AVIStreamInfo16`.
///
/// Callers must first check [`stream_info_size_is_valid`]. Assigning the Win32 `RECT` coordinates
/// into `RECT16` follows C's narrowing conversion, retaining the low 16 bits.
pub fn stream_info_a_to_16(info: &AviStreamInfoA) -> AviStreamInfo16 {
    let mut result = AviStreamInfo16 {
        fcc_type: info.fcc_type,
        fcc_handler: info.fcc_handler,
        flags: info.flags,
        caps: info.caps,
        priority: info.priority,
        language: info.language,
        scale: info.scale,
        rate: info.rate,
        start: info.start,
        length: info.length,
        initial_frames: info.initial_frames,
        suggested_buffer_size: info.suggested_buffer_size,
        quality: info.quality,
        sample_size: info.sample_size,
        frame: Rect16 {
            left: info.frame.left as i16,
            top: info.frame.top as i16,
            right: info.frame.right as i16,
            bottom: info.frame.bottom as i16,
        },
        edit_count: info.edit_count,
        format_change_count: info.format_change_count,
        name: [0; 64],
    };
    copy_c_name(&mut result.name, &info.name);
    result
}

/// Bounded equivalent of `strcpy` for the equal-sized names in these structures. Inputs without a
/// NUL terminator do not have a valid C `strcpy` source; this model preserves at most 63 bytes and
/// always terminates the destination instead of reproducing an out-of-bounds read/write.
fn copy_c_name(dst: &mut [u8; 64], src: &[u8; 64]) {
    let length = src.iter().position(|&byte| byte == 0).unwrap_or(63);
    dst[..length].copy_from_slice(&src[..length]);
    dst[length] = 0;
}
