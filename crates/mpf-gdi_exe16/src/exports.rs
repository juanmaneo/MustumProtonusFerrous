//! `gdi.exe16.spec` export metadata from Wine 11.22.

use crate::{wine_spec_unimplemented_stub, StubException, MODULE_FILE_NAME};

/// Whether an export is implemented in the Wine DLL or is a spec-level stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Pascal,
    Stub,
}

/// One named spec export, in source ordinal order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
}

/// All named entries in `gdi.exe16.spec`; intentionally excludes comments and
/// ordinal gaps.
pub const EXPORTS: [Export; 409] = [
    Export {
        ordinal: 1,
        name: "SetBkColor",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 2,
        name: "SetBkMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 3,
        name: "SetMapMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 4,
        name: "SetROP2",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 5,
        name: "SetRelAbs",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 6,
        name: "SetPolyFillMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 7,
        name: "SetStretchBltMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 8,
        name: "SetTextCharacterExtra",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 9,
        name: "SetTextColor",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 10,
        name: "SetTextJustification",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 11,
        name: "SetWindowOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 12,
        name: "SetWindowExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 13,
        name: "SetViewportOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 14,
        name: "SetViewportExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 15,
        name: "OffsetWindowOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 16,
        name: "ScaleWindowExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 17,
        name: "OffsetViewportOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 18,
        name: "ScaleViewportExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 19,
        name: "LineTo",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 20,
        name: "MoveTo",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 21,
        name: "ExcludeClipRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 22,
        name: "IntersectClipRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 23,
        name: "Arc",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 24,
        name: "Ellipse",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 25,
        name: "FloodFill",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 26,
        name: "Pie",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 27,
        name: "Rectangle",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 28,
        name: "RoundRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 29,
        name: "PatBlt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 30,
        name: "SaveDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 31,
        name: "SetPixel",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 32,
        name: "OffsetClipRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 33,
        name: "TextOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 34,
        name: "BitBlt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 35,
        name: "StretchBlt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 36,
        name: "Polygon",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 37,
        name: "Polyline",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 38,
        name: "Escape",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 39,
        name: "RestoreDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 40,
        name: "FillRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 41,
        name: "FrameRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 42,
        name: "InvertRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 43,
        name: "PaintRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 44,
        name: "SelectClipRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 45,
        name: "SelectObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 46,
        name: "BITMAPBITS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 47,
        name: "CombineRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 48,
        name: "CreateBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 49,
        name: "CreateBitmapIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 50,
        name: "CreateBrushIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 51,
        name: "CreateCompatibleBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 52,
        name: "CreateCompatibleDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 53,
        name: "CreateDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 54,
        name: "CreateEllipticRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 55,
        name: "CreateEllipticRgnIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 56,
        name: "CreateFont",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 57,
        name: "CreateFontIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 58,
        name: "CreateHatchBrush",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 60,
        name: "CreatePatternBrush",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 61,
        name: "CreatePen",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 62,
        name: "CreatePenIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 63,
        name: "CreatePolygonRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 64,
        name: "CreateRectRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 65,
        name: "CreateRectRgnIndirect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 66,
        name: "CreateSolidBrush",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 67,
        name: "DPtoLP",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 68,
        name: "DeleteDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 69,
        name: "DeleteObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 70,
        name: "EnumFonts",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 71,
        name: "EnumObjects",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 72,
        name: "EqualRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 73,
        name: "ExcludeVisRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 74,
        name: "GetBitmapBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 75,
        name: "GetBkColor",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 76,
        name: "GetBkMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 77,
        name: "GetClipBox",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 78,
        name: "GetCurrentPosition",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 79,
        name: "GetDCOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 80,
        name: "GetDeviceCaps",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 81,
        name: "GetMapMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 82,
        name: "GetObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 83,
        name: "GetPixel",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 84,
        name: "GetPolyFillMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 85,
        name: "GetROP2",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 86,
        name: "GetRelAbs",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 87,
        name: "GetStockObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 88,
        name: "GetStretchBltMode",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 89,
        name: "GetTextCharacterExtra",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 90,
        name: "GetTextColor",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 91,
        name: "GetTextExtent",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 92,
        name: "GetTextFace",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 93,
        name: "GetTextMetrics",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 94,
        name: "GetViewportExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 95,
        name: "GetViewportOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 96,
        name: "GetWindowExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 97,
        name: "GetWindowOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 98,
        name: "IntersectVisRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 99,
        name: "LPtoDP",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 100,
        name: "LineDDA",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 101,
        name: "OffsetRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 102,
        name: "OffsetVisRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 103,
        name: "PtVisible",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 104,
        name: "RectVisibleOld",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 105,
        name: "SelectVisRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 106,
        name: "SetBitmapBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 117,
        name: "SetDCOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 118,
        name: "InternalCreateDC",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 119,
        name: "AddFontResource",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 120,
        name: "GetContinuingTextExtent",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 121,
        name: "Death",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 122,
        name: "Resurrection",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 123,
        name: "PlayMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 124,
        name: "GetMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 125,
        name: "CreateMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 126,
        name: "CloseMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 127,
        name: "DeleteMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 128,
        name: "MulDiv",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 129,
        name: "SaveVisRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 130,
        name: "RestoreVisRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 131,
        name: "InquireVisRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 132,
        name: "SetEnvironment",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 133,
        name: "GetEnvironment",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 134,
        name: "GetRgnBox",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 136,
        name: "RemoveFontResource",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 137,
        name: "GSV",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 138,
        name: "DPXlate",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 139,
        name: "SetWinViewExt",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 140,
        name: "ScaleExt",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 141,
        name: "WordSet",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 142,
        name: "RectStuff",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 143,
        name: "OffsetOrg",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 144,
        name: "LockDC",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 145,
        name: "UnlockDC",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 146,
        name: "LockUnlock",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 147,
        name: "GDI_FarFrame",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 148,
        name: "SetBrushOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 149,
        name: "GetBrushOrg",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 150,
        name: "UnrealizeObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 151,
        name: "CopyMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 152,
        name: "GDIInitApp",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 153,
        name: "CreateIC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 154,
        name: "GetNearestColor",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 155,
        name: "QueryAbort",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 156,
        name: "CreateDiscardableBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 157,
        name: "CompatibleBitmap",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 158,
        name: "EnumCallback",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 159,
        name: "GetMetaFileBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 160,
        name: "SetMetaFileBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 161,
        name: "PtInRegion",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 162,
        name: "GetBitmapDimension",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 163,
        name: "SetBitmapDimension",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 164,
        name: "PixToLine",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 169,
        name: "IsDCDirty",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 170,
        name: "SetDCStatus",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 171,
        name: "LVBUNION",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 172,
        name: "SetRectRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 173,
        name: "GetClipRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 174,
        name: "BLOAT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 175,
        name: "EnumMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 176,
        name: "PlayMetaFileRecord",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 177,
        name: "RCOS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 178,
        name: "RSIN",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 179,
        name: "GetDCState",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 180,
        name: "SetDCState",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 181,
        name: "RectInRegionOld",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 182,
        name: "REQUESTSEM",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 183,
        name: "CLEARSEM",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 184,
        name: "STUFFVISIBLE",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 185,
        name: "STUFFINREGION",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 186,
        name: "DELETEABOVELINEFONTS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 188,
        name: "GetTextExtentEx",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 190,
        name: "SetDCHook",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 191,
        name: "GetDCHook",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 192,
        name: "SetHookFlags",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 193,
        name: "SetBoundsRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 194,
        name: "GetBoundsRect",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 195,
        name: "SelectBitmap",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 196,
        name: "SetMetaFileBitsBetter",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 201,
        name: "DMBITBLT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 202,
        name: "DMCOLORINFO",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 206,
        name: "dmEnumDFonts",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 207,
        name: "DMENUMOBJ",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 208,
        name: "DMOUTPUT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 209,
        name: "DMPIXEL",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 210,
        name: "dmRealizeObject",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 211,
        name: "DMSTRBLT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 212,
        name: "DMSCANLR",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 213,
        name: "BRUTE",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 214,
        name: "DMEXTTEXTOUT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 215,
        name: "DMGETCHARWIDTH",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 216,
        name: "DMSTRETCHBLT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 217,
        name: "DMDIBBITS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 218,
        name: "DMSTRETCHDIBITS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 219,
        name: "DMSETDIBTODEV",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 220,
        name: "DMTRANSPOSE",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 230,
        name: "CreatePQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 231,
        name: "MinPQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 232,
        name: "ExtractPQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 233,
        name: "InsertPQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 234,
        name: "SizePQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 235,
        name: "DeletePQ",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 240,
        name: "OpenJob",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 241,
        name: "WriteSpool",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 242,
        name: "WriteDialog",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 243,
        name: "CloseJob",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 244,
        name: "DeleteJob",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 245,
        name: "GetSpoolJob",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 246,
        name: "StartSpoolPage",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 247,
        name: "EndSpoolPage",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 248,
        name: "QueryJob",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 250,
        name: "Copy",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 253,
        name: "DeleteSpoolPage",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 254,
        name: "SpoolFile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 267,
        name: "StartDocPrintEra",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 268,
        name: "StartPagePrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 269,
        name: "WritePrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 270,
        name: "EndPagePrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 271,
        name: "AbortPrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 272,
        name: "EndDocPrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 274,
        name: "ClosePrinter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 280,
        name: "GetRealDriverInfo",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 281,
        name: "DrvSetPrinterData",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 282,
        name: "DrvGetPrinterData",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 299,
        name: "ENGINEGETCHARWIDTHEX",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 300,
        name: "EngineEnumerateFont",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 301,
        name: "EngineDeleteFont",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 302,
        name: "EngineRealizeFont",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 303,
        name: "EngineGetCharWidth",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 304,
        name: "EngineSetFontContext",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 305,
        name: "EngineGetGlyphBMP",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 306,
        name: "EngineMakeFontDir",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 307,
        name: "GetCharABCWidths",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 308,
        name: "GetOutlineTextMetrics",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 309,
        name: "GetGlyphOutline",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 310,
        name: "CreateScalableFontResource",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 311,
        name: "GetFontData",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 312,
        name: "ConvertOutLineFontFile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 313,
        name: "GetRasterizerCaps",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 314,
        name: "EngineExtTextOut",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 315,
        name: "EngineRealizeFontExt",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 316,
        name: "EngineGetCharWidthStr",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 317,
        name: "EngineGetGlyphBmpExt",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 330,
        name: "EnumFontFamilies",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 332,
        name: "GetKerningPairs",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 345,
        name: "GetTextAlign",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 346,
        name: "SetTextAlign",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 347,
        name: "MFDRAWTEXT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 348,
        name: "Chord",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 349,
        name: "SetMapperFlags",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 350,
        name: "GetCharWidth",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 351,
        name: "ExtTextOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 352,
        name: "GetPhysicalFontHandle",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 353,
        name: "GetAspectRatioFilter",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 354,
        name: "ShrinkGDIHeap",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 355,
        name: "FTrapping0",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 360,
        name: "CreatePalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 361,
        name: "GDISelectPalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 362,
        name: "GDIRealizePalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 363,
        name: "GetPaletteEntries",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 364,
        name: "SetPaletteEntries",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 365,
        name: "RealizeDefaultPalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 366,
        name: "UpdateColors",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 367,
        name: "AnimatePalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 368,
        name: "ResizePalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 370,
        name: "GetNearestPaletteIndex",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 372,
        name: "ExtFloodFill",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 373,
        name: "SetSystemPaletteUse",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 374,
        name: "GetSystemPaletteUse",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 375,
        name: "GetSystemPaletteEntries",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 376,
        name: "ResetDC",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 377,
        name: "StartDoc",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 378,
        name: "EndDoc",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 379,
        name: "StartPage",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 380,
        name: "EndPage",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 381,
        name: "SetAbortProc",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 382,
        name: "AbortDoc",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 400,
        name: "FastWindowFrame",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 401,
        name: "GDIMOVEBITMAP",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 402,
        name: "GDIGETBITSGLOBAL",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 403,
        name: "GdiInit2",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 404,
        name: "GetTTGlyphIndexMap",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 405,
        name: "FinalGdiInit",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 406,
        name: "CREATEREALBITMAPINDIRECT",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 407,
        name: "CreateUserBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 408,
        name: "CREATEREALBITMAP",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 409,
        name: "CreateUserDiscardableBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 410,
        name: "IsValidMetaFile",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 411,
        name: "GetCurLogFont",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 412,
        name: "IsDCCurrentPalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 439,
        name: "StretchDIBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 440,
        name: "SetDIBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 441,
        name: "GetDIBits",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 442,
        name: "CreateDIBitmap",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 443,
        name: "SetDIBitsToDevice",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 444,
        name: "CreateRoundRectRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 445,
        name: "CreateDIBPatternBrush",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 449,
        name: "DEVICECOLORMATCH",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 450,
        name: "PolyPolygon",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 451,
        name: "CreatePolyPolygonRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 452,
        name: "GdiSeeGdiDo",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 460,
        name: "GDITASKTERMINATION",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 461,
        name: "SetObjectOwner",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 462,
        name: "IsGDIObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 463,
        name: "MakeObjectPrivate",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 464,
        name: "FIXUPBOGUSPUBLISHERMETAFILE",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 465,
        name: "RectVisible",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 466,
        name: "RectInRegion",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 467,
        name: "UNICODETOANSI",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 468,
        name: "GetBitmapDimensionEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 469,
        name: "GetBrushOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 470,
        name: "GetCurrentPositionEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 471,
        name: "GetTextExtentPoint",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 472,
        name: "GetViewportExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 473,
        name: "GetViewportOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 474,
        name: "GetWindowExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 475,
        name: "GetWindowOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 476,
        name: "OffsetViewportOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 477,
        name: "OffsetWindowOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 478,
        name: "SetBitmapDimensionEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 479,
        name: "SetViewportExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 480,
        name: "SetViewportOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 481,
        name: "SetWindowExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 482,
        name: "SetWindowOrgEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 483,
        name: "MoveToEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 484,
        name: "ScaleViewportExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 485,
        name: "ScaleWindowExtEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 486,
        name: "GetAspectRatioFilterEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 489,
        name: "CreateDIBSection",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 490,
        name: "CloseEnhMetafile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 491,
        name: "CopyEnhMetafile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 492,
        name: "CreateEnhMetafile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 493,
        name: "DeleteEnhMetafile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 495,
        name: "GDIComment",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 496,
        name: "GetEnhMetafile",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 497,
        name: "GetEnhMetafileBits",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 498,
        name: "GetEnhMetafileDescription",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 499,
        name: "GetEnhMetafileHeader",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 501,
        name: "GetEnhMetafilePaletteEntries",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 502,
        name: "PolyBezier",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 503,
        name: "PolyBezierTo",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 504,
        name: "PlayEnhMetafileRecord",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 505,
        name: "SetEnhMetafileBits",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 506,
        name: "SetMetaRgn",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 508,
        name: "ExtSelectClipRgn",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 511,
        name: "AbortPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 512,
        name: "BeginPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 513,
        name: "CloseFigure",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 514,
        name: "EndPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 515,
        name: "FillPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 516,
        name: "FlattenPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 517,
        name: "GetPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 518,
        name: "PathToRegion",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 519,
        name: "SelectClipPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 520,
        name: "StrokeAndFillPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 521,
        name: "StrokePath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 522,
        name: "WidenPath",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 523,
        name: "ExtCreatePen",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 524,
        name: "GetArcDirection",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 525,
        name: "SetArcDirection",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 526,
        name: "GetMiterLimit",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 527,
        name: "SetMiterLimit",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 528,
        name: "GDIParametersInfo",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 529,
        name: "CreateHalftonePalette",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 530,
        name: "RawTextOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 531,
        name: "RawExtTextOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 532,
        name: "RawGetTextExtent",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 536,
        name: "BiDiLayout",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 538,
        name: "BiDiCreateTabString",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 540,
        name: "BiDiGlyphOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 543,
        name: "BiDiGetStringExtent",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 555,
        name: "BiDiDeleteString",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 556,
        name: "BiDiSetDefaults",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 558,
        name: "BiDiGetDefaults",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 560,
        name: "BiDiShape",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 561,
        name: "BiDiFontComplement",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 564,
        name: "BiDiSetKashida",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 565,
        name: "BiDiKExtTextOut",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 566,
        name: "BiDiShapeEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 569,
        name: "BiDiCreateStringEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 571,
        name: "GetTextExtentRtoL",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 572,
        name: "GetHDCCharSet",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 573,
        name: "BiDiLayoutEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 602,
        name: "SetDIBColorTable",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 603,
        name: "GetDIBColorTable",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 604,
        name: "SetSolidBrush",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 605,
        name: "SysDeleteObject",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 606,
        name: "SetMagicColors",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 607,
        name: "GetRegionData",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 608,
        name: "ExtCreateRegion",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 609,
        name: "GdiFreeResources",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 610,
        name: "GdiSignalProc32",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 611,
        name: "GetRandomRgn",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 612,
        name: "GetTextCharset",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 613,
        name: "EnumFontFamiliesEx",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 614,
        name: "AddLpkToGDI",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 615,
        name: "GetCharacterPlacement",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 616,
        name: "GetFontLanguageInfo",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 650,
        name: "BuildInverseTableDIB",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 701,
        name: "GDITHKCONNECTIONDATALS",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 702,
        name: "FT_GDIFTHKTHKCONNECTIONDATA",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 703,
        name: "FDTHKCONNECTIONDATASL",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 704,
        name: "ICMTHKCONNECTIONDATASL",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 820,
        name: "ICMCreateTransform",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 821,
        name: "ICMDeleteTransform",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 822,
        name: "ICMTranslateRGB",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 823,
        name: "ICMTranslateRGBs",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 824,
        name: "ICMCheckColorsInGamut",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 1000,
        name: "SetLayout",
        kind: ExportKind::Pascal,
    },
    Export {
        ordinal: 1001,
        name: "GetLayout",
        kind: ExportKind::Stub,
    },
];

/// Looks up a spec export by its ordinal.
pub fn export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.ordinal == ordinal)
}

/// Looks up an export kind by its case-sensitive spec name.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|export| export.name == name)
        .map(|export| export.kind)
}

/// Returns Wine's unimplemented-stub exception record only for names
/// declared `stub` in the spec; implemented and unknown names return `None`.
pub fn stub_export(name: &str) -> Option<StubException> {
    let export = EXPORTS.iter().find(|export| export.name == name)?;
    if export.kind != ExportKind::Stub {
        return None;
    }
    Some(wine_spec_unimplemented_stub(MODULE_FILE_NAME, export.name))
}
