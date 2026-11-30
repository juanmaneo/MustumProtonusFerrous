/// `LF_FACESIZE` from the Win32 GDI headers.
pub const LF_FACESIZE: usize = 32;

/// Portable representation of the scalar and fixed-face-name fields copied from `LOGFONT16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogFont16 {
    pub height: i32,
    pub width: i32,
    pub escapement: i32,
    pub orientation: i32,
    pub weight: i32,
    pub italic: u8,
    pub underline: u8,
    pub strike_out: u8,
    pub char_set: u8,
    pub out_precision: u8,
    pub clip_precision: u8,
    pub quality: u8,
    pub pitch_and_family: u8,
    pub face_name: [u8; LF_FACESIZE],
}

/// Portable representation of the corresponding `LOGFONTA` fields.
///
/// These fields have the same values/layout semantics used by the wrapper; the C `LOGFONT` data
/// itself is not exposed as an ABI-compatible Rust struct.
pub type LogFont32 = LogFont16;

/// Mirrors the assignments in `ChooseFont16` in both directions. The source uses
/// `lstrcpynA(..., LF_FACESIZE)`, which copies at most 31 bytes and terminates the destination.
pub fn copy_logfont16_to_32(from: &LogFont16) -> LogFont32 {
    let mut face_name = [0; LF_FACESIZE];
    let source_len = from
        .face_name
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(LF_FACESIZE);
    let copied_len = source_len.min(LF_FACESIZE - 1);
    face_name[..copied_len].copy_from_slice(&from.face_name[..copied_len]);

    LogFont32 {
        height: from.height,
        width: from.width,
        escapement: from.escapement,
        orientation: from.orientation,
        weight: from.weight,
        italic: from.italic,
        underline: from.underline,
        strike_out: from.strike_out,
        char_set: from.char_set,
        out_precision: from.out_precision,
        clip_precision: from.clip_precision,
        quality: from.quality,
        pitch_and_family: from.pitch_and_family,
        face_name,
    }
}
