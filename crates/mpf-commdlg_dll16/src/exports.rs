/// An export declared by `dlls/commdlg.dll16/commdlg.dll16.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
}

/// Named exports from `commdlg.dll16.spec`, in spec order. Commented-out shared-data exports are
/// omitted; the `LOADALTERBITMAP` ordinal 9 is also commented out.
pub const EXPORTS: [Export; 19] = [
    Export {
        ordinal: 1,
        name: "GetOpenFileName",
    },
    Export {
        ordinal: 2,
        name: "GetSaveFileName",
    },
    Export {
        ordinal: 5,
        name: "ChooseColor",
    },
    Export {
        ordinal: 6,
        name: "FileOpenDlgProc",
    },
    Export {
        ordinal: 7,
        name: "FileSaveDlgProc",
    },
    Export {
        ordinal: 8,
        name: "ColorDlgProc",
    },
    Export {
        ordinal: 11,
        name: "FindText",
    },
    Export {
        ordinal: 12,
        name: "ReplaceText",
    },
    Export {
        ordinal: 13,
        name: "FindTextDlgProc",
    },
    Export {
        ordinal: 14,
        name: "ReplaceTextDlgProc",
    },
    Export {
        ordinal: 15,
        name: "ChooseFont",
    },
    Export {
        ordinal: 16,
        name: "FormatCharDlgProc",
    },
    Export {
        ordinal: 18,
        name: "FontStyleEnumProc",
    },
    Export {
        ordinal: 19,
        name: "FontFamilyEnumProc",
    },
    Export {
        ordinal: 20,
        name: "PrintDlg",
    },
    Export {
        ordinal: 21,
        name: "PrintDlgProc",
    },
    Export {
        ordinal: 22,
        name: "PrintSetupDlgProc",
    },
    Export {
        ordinal: 26,
        name: "CommDlgExtendedError",
    },
    Export {
        ordinal: 27,
        name: "GetFileTitle",
    },
];
