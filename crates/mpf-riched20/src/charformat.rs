//! `CHARFORMAT2W` constants (`richedit.h`) and the `ME_ApplyStyle` merge from Wine `style.c`.

pub const CFM_BOLD: u32 = 0x0000_0001;
pub const CFM_ITALIC: u32 = 0x0000_0002;
pub const CFM_UNDERLINE: u32 = 0x0000_0004;
pub const CFM_STRIKEOUT: u32 = 0x0000_0008;
pub const CFM_PROTECTED: u32 = 0x0000_0010;
pub const CFM_LINK: u32 = 0x0000_0020;
pub const CFM_SMALLCAPS: u32 = 0x0000_0040;
pub const CFM_ALLCAPS: u32 = 0x0000_0080;
pub const CFM_HIDDEN: u32 = 0x0000_0100;
pub const CFM_OUTLINE: u32 = 0x0000_0200;
pub const CFM_SHADOW: u32 = 0x0000_0400;
pub const CFM_EMBOSS: u32 = 0x0000_0800;
pub const CFM_IMPRINT: u32 = 0x0000_1000;
pub const CFM_DISABLED: u32 = 0x0000_2000;
pub const CFM_REVISED: u32 = 0x0000_4000;
pub const CFM_REVAUTHOR: u32 = 0x0000_8000;
pub const CFM_SUBSCRIPT: u32 = 0x0003_0000;
pub const CFM_SUPERSCRIPT: u32 = 0x0003_0000;
pub const CFM_ANIMATION: u32 = 0x0004_0000;
pub const CFM_STYLE: u32 = 0x0008_0000;
pub const CFM_KERNING: u32 = 0x0010_0000;
pub const CFM_SPACING: u32 = 0x0020_0000;
pub const CFM_WEIGHT: u32 = 0x0040_0000;
pub const CFM_UNDERLINETYPE: u32 = 0x0080_0000;
pub const CFM_LCID: u32 = 0x0200_0000;
pub const CFM_BACKCOLOR: u32 = 0x0400_0000;
pub const CFM_CHARSET: u32 = 0x0800_0000;
pub const CFM_OFFSET: u32 = 0x1000_0000;
pub const CFM_FACE: u32 = 0x2000_0000;
pub const CFM_COLOR: u32 = 0x4000_0000;
pub const CFM_SIZE: u32 = 0x8000_0000;

pub const CFE_BOLD: u32 = CFM_BOLD;
pub const CFE_ITALIC: u32 = CFM_ITALIC;
pub const CFE_UNDERLINE: u32 = CFM_UNDERLINE;
pub const CFE_STRIKEOUT: u32 = CFM_STRIKEOUT;
pub const CFE_PROTECTED: u32 = CFM_PROTECTED;
pub const CFE_LINK: u32 = CFM_LINK;
pub const CFE_SMALLCAPS: u32 = CFM_SMALLCAPS;
pub const CFE_ALLCAPS: u32 = CFM_ALLCAPS;
pub const CFE_HIDDEN: u32 = CFM_HIDDEN;
pub const CFE_OUTLINE: u32 = CFM_OUTLINE;
pub const CFE_SHADOW: u32 = CFM_SHADOW;
pub const CFE_EMBOSS: u32 = CFM_EMBOSS;
pub const CFE_IMPRINT: u32 = CFM_IMPRINT;
pub const CFE_DISABLED: u32 = CFM_DISABLED;
pub const CFE_REVISED: u32 = CFM_REVISED;
pub const CFE_SUBSCRIPT: u32 = 0x0001_0000;
pub const CFE_SUPERSCRIPT: u32 = 0x0002_0000;
pub const CFE_AUTOCOLOR: u32 = 0x4000_0000;
pub const CFE_AUTOBACKCOLOR: u32 = CFM_BACKCOLOR;

pub const CFU_UNDERLINENONE: u8 = 0x00;
pub const CFU_UNDERLINE: u8 = 0x01;
pub const CFU_UNDERLINEWORD: u8 = 0x02;
pub const CFU_UNDERLINEDOUBLE: u8 = 0x03;
pub const CFU_UNDERLINEDOTTED: u8 = 0x04;
pub const CFU_CF1UNDERLINE: u8 = 0xFF;

pub const FW_NORMAL: u16 = 400;
pub const FW_BOLD: u16 = 700;
/// `yHeightCharPtsMost` (richedit.h): the largest size in points.
pub const Y_HEIGHT_CHAR_PTS_MOST: i32 = 1638;

/// The portable fields of `CHARFORMAT2W`; `cbSize` and the reserved fields are omitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CharFormat {
    pub mask: u32,
    pub effects: u32,
    pub height: i32,
    pub offset: i32,
    pub text_color: u32,
    pub charset: u8,
    pub pitch_and_family: u8,
    pub face_name: Vec<u16>,
    pub weight: u16,
    pub spacing: i16,
    pub back_color: u32,
    pub lcid: u32,
    pub kerning: u16,
    pub style: i16,
    pub underline_type: u8,
    pub animation: u8,
    pub rev_author: u8,
}

impl CharFormat {
    /// The merge performed by `ME_ApplyStyle`: `self` is the source style, `modifier` the
    /// requested change. Returns the format of the resulting style.
    pub fn apply(&self, modifier: &CharFormat) -> CharFormat {
        let mut fmt = self.clone();
        let m = modifier.mask;
        macro_rules! copy {
            ($mask:expr, $field:ident) => {
                if m & $mask != 0 {
                    fmt.mask |= $mask;
                    fmt.$field.clone_from(&modifier.$field);
                }
            };
        }
        copy!(CFM_ANIMATION, animation);
        copy!(CFM_BACKCOLOR, back_color);
        copy!(CFM_CHARSET, charset);
        copy!(CFM_COLOR, text_color);
        copy!(CFM_FACE, face_name);
        copy!(CFM_KERNING, kerning);
        copy!(CFM_LCID, lcid);
        copy!(CFM_OFFSET, offset);
        copy!(CFM_REVAUTHOR, rev_author);
        if m & CFM_SIZE != 0 {
            fmt.mask |= CFM_SIZE;
            fmt.height = modifier.height.min(Y_HEIGHT_CHAR_PTS_MOST * 20);
        }
        copy!(CFM_SPACING, spacing);
        copy!(CFM_STYLE, style);
        copy!(CFM_WEIGHT, weight);
        copy!(CFM_FACE, pitch_and_family);

        fmt.effects &= !m;
        fmt.effects |= modifier.effects & m;
        fmt.mask |= m;
        if m & CFM_COLOR != 0 {
            if modifier.effects & CFE_AUTOCOLOR != 0 {
                fmt.effects |= CFE_AUTOCOLOR;
            } else {
                fmt.effects &= !CFE_AUTOCOLOR;
            }
        }
        copy!(CFM_UNDERLINETYPE, underline_type);
        if m & CFM_UNDERLINETYPE != 0 && m & CFM_UNDERLINE == 0 {
            fmt.mask |= CFM_UNDERLINE;
            if modifier.underline_type == CFU_UNDERLINENONE {
                fmt.effects &= !CFE_UNDERLINE;
            } else {
                fmt.effects |= CFE_UNDERLINE;
            }
        }
        if m & CFM_BOLD != 0 && m & CFM_WEIGHT == 0 {
            fmt.weight = if modifier.effects & CFE_BOLD != 0 {
                FW_BOLD
            } else {
                FW_NORMAL
            };
        } else if m & CFM_WEIGHT != 0 && m & CFM_BOLD == 0 {
            if modifier.weight > FW_NORMAL {
                fmt.effects |= CFE_BOLD;
            } else {
                fmt.effects &= !CFE_BOLD;
            }
        }
        fmt
    }
}
