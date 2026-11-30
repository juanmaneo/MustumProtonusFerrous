/// Print-dialog flags removed before calling `PrintDlgA`, from `commdlg.h`.
pub const PD_ENABLEPRINTHOOK: u32 = 0x0000_1000;
pub const PD_ENABLESETUPHOOK: u32 = 0x0000_2000;
pub const PD_ENABLEPRINTTEMPLATE: u32 = 0x0000_4000;
pub const PD_ENABLESETUPTEMPLATE: u32 = 0x0000_8000;
pub const PD_ENABLEPRINTTEMPLATEHANDLE: u32 = 0x0001_0000;
pub const PD_ENABLESETUPTEMPLATEHANDLE: u32 = 0x0002_0000;

const UNSUPPORTED_16BIT_FLAGS: u32 = PD_ENABLEPRINTHOOK
    | PD_ENABLESETUPHOOK
    | PD_ENABLEPRINTTEMPLATE
    | PD_ENABLEPRINTTEMPLATEHANDLE
    | PD_ENABLESETUPTEMPLATE
    | PD_ENABLESETUPTEMPLATEHANDLE;

/// The `Flags` value assigned to the temporary `PRINTDLGA` by `PrintDlg16`.
pub fn print_dialog_flags(flags: u32) -> u32 {
    flags & !UNSUPPORTED_16BIT_FLAGS
}

/// Resulting `lStructSize` passed to `PrintDlgA`. Wine first assigns the Win32 structure size,
/// then subtracts one if the caller's Win16 structure size is wrong to trigger `CDERR_STRUCTSIZE`.
pub fn print_dialog_struct_size(input_size: u32, expected_16_size: u32, win32_size: u32) -> u32 {
    if input_size == expected_16_size {
        win32_size
    } else {
        win32_size.wrapping_sub(1)
    }
}

/// The input/output values copied between `PRINTDLG16` and the temporary `PRINTDLGA`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrintDialog16 {
    pub hwnd_owner: u16,
    pub h_dev_mode: u16,
    pub h_dev_names: u16,
    pub h_dc: u16,
    pub flags: u32,
    pub from_page: u16,
    pub to_page: u16,
    pub min_page: u16,
    pub max_page: u16,
    pub copies: u16,
}

/// The data values placed in `PRINTDLGA` before the call to the OS common dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrintDialog32Fields {
    pub hwnd_owner: u32,
    pub flags: u32,
    pub from_page: u16,
    pub to_page: u16,
    pub min_page: u16,
    pub max_page: u16,
    pub copies: u16,
}

impl PrintDialog16 {
    /// Constructs the non-handle fields of the temporary `PRINTDLGA`.
    pub fn to_32_fields(self) -> PrintDialog32Fields {
        PrintDialog32Fields {
            hwnd_owner: u32::from(self.hwnd_owner),
            flags: print_dialog_flags(self.flags),
            from_page: self.from_page,
            to_page: self.to_page,
            min_page: self.min_page,
            max_page: self.max_page,
            copies: self.copies,
        }
    }

    /// Applies the fields copied back by `PrintDlg16` when the underlying call succeeds.
    pub fn apply_success(&mut self, h_dc_16: u16, returned: PrintDialog32Fields) {
        self.h_dc = h_dc_16;
        self.from_page = returned.from_page;
        self.to_page = returned.to_page;
        self.min_page = returned.min_page;
        self.max_page = returned.max_page;
        self.copies = returned.copies;
    }
}

/// Models `global_handle_from_16` / `global_handle_to_16`'s portable byte-copy operation.
/// A null global handle remains null; non-null blocks are copied byte-for-byte.
pub fn copy_global_block(source: Option<&[u8]>) -> Option<Vec<u8>> {
    source.map(<[u8]>::to_vec)
}
