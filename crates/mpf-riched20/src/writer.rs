//! Deterministic output from Wine `writer.c`. OS code-page conversion is supplied by the caller.
use crate::{charformat::*, reader::charset_to_codepage};

fn escaped_byte(output: &mut Vec<u8>, byte: u8) {
    if matches!(byte, b'{' | b'}' | b'\\') {
        output.push(b'\\');
    }
    output.push(byte);
}

/// `ME_StreamOutRTFText` in non-UTF-8 mode. The encoder is called once per non-ASCII
/// UTF-16 unit. `None` means Wine's `unknown` result (use a signed `\uN?` escape).
/// Empty encodings also fall back to Unicode instead of reading C's uninitialized buffer.
/// As in C, an encoding beginning with ASCII emits only its first byte; otherwise every
/// byte is hex escaped. The caller owns code-page selection and best-fit policy.
pub fn escape_text(text: &[u16], mut encode: impl FnMut(u16) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut output = Vec::new();
    for &unit in text {
        if unit < 128 {
            escaped_byte(&mut output, unit as u8);
            continue;
        }
        match encode(unit) {
            Some(bytes) if !bytes.is_empty() => {
                if bytes[0] < 128 {
                    escaped_byte(&mut output, bytes[0]);
                } else {
                    for byte in bytes {
                        output.extend_from_slice(format!("\\'{byte:02x}").as_bytes());
                    }
                }
            }
            _ => output.extend_from_slice(format!("\\u{}?", unit as i16).as_bytes()),
        }
    }
    output
}

/// UTF-8 branch of `ME_StreamOutRTFText`, including its 682-unit conversion boundaries.
/// A surrogate pair split across that boundary becomes two replacement characters.
pub fn escape_utf8(text: &[u16]) -> Vec<u8> {
    let mut output = Vec::new();
    for chunk in text.chunks(4096 / 6) {
        for byte in String::from_utf16_lossy(chunk).bytes() {
            escaped_byte(&mut output, byte);
        }
    }
    output
}

/// `ME_StreamOutHexData`: lowercase hexadecimal, 40 bytes per line, including a final LF.
pub fn hex_data(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::new();
    for line in data.chunks(40) {
        for &byte in line {
            output.push(HEX[usize::from(byte >> 4)] as char);
            output.push(HEX[usize::from(byte & 15)] as char);
        }
        output.push('\n');
    }
    output
}

/// The header charset, after the caller resolves the OS default code page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderCharset {
    Ansi,
    Mac,
    Pc,
    Pca,
}

/// Header serialization from `ME_StreamOutRTFHeader`. OS locale/code-page queries are explicit
/// inputs. Code page 65001 writes `\urtf`, regardless of the charset argument.
pub fn header(charset: HeaderCharset, codepage: u32, language: u16) -> String {
    let mut result = if codepage == 65001 {
        "{\\urtf".to_owned()
    } else {
        let charset = match charset {
            HeaderCharset::Ansi => "ansi",
            HeaderCharset::Mac => "mac",
            HeaderCharset::Pc => "pc",
            HeaderCharset::Pca => "pca",
        };
        format!("{{\\rtf1\\{charset}\\ansicpg{codepage}\\uc1")
    };
    result.push_str(&format!("\\deff0\\deflang{language}\\deflangfe{language}"));
    result
}

/// Font/colour tables and the character-format delta state of `ME_OutStream`.
#[derive(Debug)]
pub struct Writer {
    fonts: Vec<(Vec<u16>, u8)>,
    colors: Vec<u32>,
    current: CharFormat,
    default_codepage: u32,
    codepage: u32,
}

impl Writer {
    pub fn new(default_codepage: u32) -> Self {
        Self {
            fonts: Vec::new(),
            colors: vec![0],
            current: CharFormat {
                effects: CFE_AUTOCOLOR | CFE_AUTOBACKCOLOR,
                underline_type: CFU_UNDERLINE,
                ..CharFormat::default()
            },
            default_codepage,
            codepage: 0,
        }
    }

    pub fn codepage(&self) -> u32 {
        self.codepage
    }

    /// `add_font_to_fonttbl`; returns its index, or None if CFM_FACE is unset or the table is full.
    pub fn add_font(&mut self, format: &CharFormat) -> Option<usize> {
        if format.mask & CFM_FACE == 0 {
            return None;
        }
        let charset = if format.mask & CFM_CHARSET != 0 {
            format.charset
        } else {
            1
        };
        if let Some(i) = self
            .fonts
            .iter()
            .position(|(name, cs)| name == &format.face_name && *cs == charset)
        {
            return Some(i);
        }
        if self.fonts.len() == 8192 {
            return None;
        }
        self.fonts.push((format.face_name.clone(), charset));
        Some(self.fonts.len() - 1)
    }

    /// `find_font_in_fonttbl`, with an empty table safely returning None.
    pub fn find_font(&self, format: &CharFormat) -> Option<usize> {
        let face = if format.mask & CFM_FACE != 0 {
            &format.face_name
        } else {
            &self.fonts.first()?.0
        };
        self.fonts.iter().position(|(name, cs)| {
            name == face && (format.mask & CFM_CHARSET == 0 || *cs == format.charset)
        })
    }

    /// `add_color_to_colortbl`; automatic colour reserves index zero. The capacity includes it.
    pub fn add_color(&mut self, color: u32) -> Option<usize> {
        let index = self.find_color(color);
        if index != 0 {
            return Some(index);
        }
        if self.colors.len() == 1024 {
            return None;
        }
        self.colors.push(color);
        Some(self.colors.len() - 1)
    }

    /// The output index from `find_color_in_colortbl` (zero when absent).
    pub fn find_color(&self, color: u32) -> usize {
        self.colors
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(i, &c)| (c == color).then_some(i))
            .unwrap_or(0)
    }

    /// Serialization from `stream_out_font_and_colour_tbls`. Font names are length-delimited
    /// UTF-16; the caller supplies the same conversion policy as for ordinary text.
    pub fn tables(&self, mut encode: impl FnMut(u16) -> Option<Vec<u8>>) -> Vec<u8> {
        let mut result = b"{\\fonttbl".to_vec();
        for (i, (name, charset)) in self.fonts.iter().enumerate() {
            let prefix = if *charset == 1 {
                format!("{{\\f{i} ")
            } else {
                format!("{{\\f{i}\\fcharset{charset} ")
            };
            result.extend_from_slice(prefix.as_bytes());
            let escaped = if self.default_codepage == 65001 {
                escape_utf8(name)
            } else {
                escape_text(name, &mut encode)
            };
            result.extend_from_slice(&escaped);
            result.extend_from_slice(b";}");
        }
        result.extend_from_slice(b"}\r\n{\\colortbl;");
        for color in &self.colors[1..] {
            result.extend_from_slice(
                format!(
                    "\\red{}\\green{}\\blue{};",
                    color & 255,
                    (color >> 8) & 255,
                    (color >> 16) & 255
                )
                .as_bytes(),
            );
        }
        result.extend_from_slice(b"}\r\n");
        result
    }

    /// `ME_StreamOutRTFCharProps`: emit only changes, then remember the complete format.
    pub fn char_properties(&mut self, format: &CharFormat) -> String {
        let old = &self.current;
        let changed = old.effects ^ format.effects;
        let mut out = String::new();
        for (effect, name) in [
            (CFE_ALLCAPS, "caps"),
            (CFE_BOLD, "b"),
            (CFE_DISABLED, "disabled"),
            (CFE_EMBOSS, "embo"),
            (CFE_HIDDEN, "v"),
            (CFE_IMPRINT, "impr"),
            (CFE_ITALIC, "i"),
            (CFE_OUTLINE, "outl"),
            (CFE_PROTECTED, "protect"),
            (CFE_SHADOW, "shad"),
            (CFE_SMALLCAPS, "scaps"),
            (CFE_STRIKEOUT, "strike"),
        ] {
            if changed & effect != 0 {
                out.push('\\');
                out.push_str(name);
                if format.effects & effect == 0 {
                    out.push('0');
                }
            }
        }
        for (auto, previous, color, name) in [
            (
                CFE_AUTOBACKCOLOR,
                old.back_color,
                format.back_color,
                "highlight",
            ),
            (CFE_AUTOCOLOR, old.text_color, format.text_color, "cf"),
        ] {
            if changed & auto != 0 || (format.effects & auto == 0 && previous != color) {
                let index = if format.effects & auto != 0 {
                    0
                } else {
                    self.find_color(color)
                };
                out.push_str(&format!("\\{name}{index}"));
            }
        }
        if old.animation != format.animation {
            out.push_str(&format!("\\animtext{}", format.animation));
        }
        if old.kerning != format.kerning {
            out.push_str(&format!("\\kerning{}", format.kerning));
        }
        if old.lcid != format.lcid {
            if format.lcid as u16 == 1024 {
                out.push_str("\\noproof\\lang1024\\langnp1024\\langfe1024\\langfenp1024");
            } else {
                out.push_str(&format!("\\lang{}", format.lcid as u16));
            }
        }
        if old.offset != format.offset {
            if format.offset >= 0 {
                out.push_str(&format!("\\up{}", format.offset));
            } else {
                out.push_str(&format!("\\dn{}", -i64::from(format.offset)));
            }
        }
        if old.height != format.height {
            out.push_str(&format!("\\fs{}", format.height / 10));
        }
        if old.spacing != format.spacing {
            out.push_str(&format!(
                "\\expnd{}\\expndtw{}",
                (i32::from(format.spacing) / 5) as u32,
                i32::from(format.spacing) as u32
            ));
        }
        if changed & CFM_SUBSCRIPT != 0 {
            out.push_str(if format.effects & CFE_SUBSCRIPT != 0 {
                "\\sub"
            } else if format.effects & CFE_SUPERSCRIPT != 0 {
                "\\super"
            } else {
                "\\nosupersub"
            });
        }
        if changed & CFE_UNDERLINE != 0 || old.underline_type != format.underline_type {
            let kind = if format.effects & CFE_UNDERLINE != 0 {
                format.underline_type
            } else {
                CFU_UNDERLINENONE
            };
            out.push_str(match kind {
                CFU_UNDERLINE => "\\ul",
                CFU_UNDERLINEDOTTED => "\\uld",
                CFU_UNDERLINEDOUBLE => "\\uldb",
                CFU_UNDERLINEWORD => "\\ulw",
                _ => "\\ulnone",
            });
        }
        if old.face_name != format.face_name || old.charset != format.charset {
            if let Some(index) = self.find_font(format) {
                out.push_str(&format!("\\f{index}"));
                if self.default_codepage != 65001 {
                    self.codepage = if self.fonts[index].1 == 1 {
                        self.default_codepage
                    } else {
                        charset_to_codepage(i32::from(self.fonts[index].1))
                    };
                }
            }
        }
        if !out.is_empty() {
            out.push(' ');
        }
        self.current = format.clone();
        out
    }
}
