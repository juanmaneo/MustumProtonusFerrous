use crate::{wine_spec_unimplemented_stub, StubException};

/// How the `.spec` entry is implemented by Wine's `display.drv16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Stub,
    Implemented,
}

/// One export from `display.drv16.spec`, in source order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
}

const fn stub(ordinal: u16, name: &'static str) -> Export {
    Export {
        ordinal,
        name,
        kind: ExportKind::Stub,
    }
}

const fn implemented(ordinal: u16, name: &'static str) -> Export {
    Export {
        ordinal,
        name,
        kind: ExportKind::Implemented,
    }
}

/// The 51 exports in `dlls/display.drv16/display.drv16.spec`, preserving ordinal
/// and spec-file order. The spec marks 45 entries as `stub`.
pub const EXPORTS: [Export; 51] = [
    stub(1, "BitBlt"),
    stub(2, "ColorInfo"),
    stub(3, "Control"),
    stub(4, "Disable"),
    stub(5, "Enable"),
    stub(6, "EnumFonts"),
    stub(7, "EnumObj"),
    stub(8, "Output"),
    stub(9, "Pixel"),
    stub(10, "RealizeObject"),
    stub(11, "StrBlt"),
    stub(12, "ScanLR"),
    stub(13, "DeviceMode"),
    stub(14, "ExtTextOut"),
    stub(15, "GetCharWidth"),
    stub(16, "DeviceBitmap"),
    stub(17, "FastBorder"),
    stub(18, "SetAttribute"),
    stub(19, "DeviceBitmapBits"),
    stub(20, "CreateBitmap"),
    stub(21, "DIBScreenBlt"),
    stub(22, "SetPalette"),
    stub(23, "GetPalette"),
    stub(24, "SetPaletteTranslate"),
    stub(25, "GetPaletteTranslate"),
    stub(26, "UpdateColors"),
    stub(27, "StretchBlt"),
    stub(28, "StretchDIBits"),
    stub(29, "SelectBitmap"),
    stub(30, "BitmapBits"),
    stub(31, "ReEnable"),
    stub(39, "DIBBlt"),
    stub(40, "CreateDIBitmap"),
    stub(41, "DIBToDevice"),
    stub(90, "Do_Polylines"),
    stub(91, "Do_Scanlines"),
    stub(92, "SaveScreenBitmap"),
    implemented(101, "Inquire"),
    implemented(102, "SetCursor"),
    implemented(103, "MoveCursor"),
    implemented(104, "CheckCursor"),
    stub(400, "PExtTextOut"),
    stub(401, "PStrBlt"),
    stub(402, "RExtTextOut"),
    stub(403, "RStrBlt"),
    implemented(450, "GetDriverResourceID"),
    implemented(500, "UserRepaintDisable"),
    stub(501, "ORDINAL_ONLY1"),
    stub(502, "ORDINAL_ONLY2"),
    stub(600, "InkReady"),
    stub(601, "GetLPDevice"),
];

/// Return the exception record for an exported `@ stub` name. Names are
/// case-sensitive, and implemented exports do not produce stub records.
pub fn export_stub(name: &str) -> Option<StubException> {
    let export = EXPORTS.iter().find(|export| export.name == name)?;
    (export.kind == ExportKind::Stub)
        .then(|| wine_spec_unimplemented_stub("display.drv16", export.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_constructor_preserves_metadata_and_marks_the_export_as_stub() {
        assert_eq!(
            stub(1, "BitBlt"),
            Export {
                ordinal: 1,
                name: "BitBlt",
                kind: ExportKind::Stub,
            }
        );
    }

    #[test]
    fn implemented_constructor_preserves_metadata_and_marks_the_export_implemented() {
        assert_eq!(
            implemented(101, "Inquire"),
            Export {
                ordinal: 101,
                name: "Inquire",
                kind: ExportKind::Implemented,
            }
        );
    }
}
