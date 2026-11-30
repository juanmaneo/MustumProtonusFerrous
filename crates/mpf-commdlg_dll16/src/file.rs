/// Win16 open-file flags used by the wrapper.
pub const OFN_ENABLEHOOK: u32 = 0x0000_0020;
pub const OFN_ENABLETEMPLATE: u32 = 0x0000_0040;
pub const OFN_ENABLETEMPLATEHANDLE: u32 = 0x0000_0080;

/// The callback hook choice after conversion. Wine uses a dummy hook to force the old dialog
/// style, replacing it with a thunk only when the Win16 caller enabled a hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialogHook {
    DummyLegacyStyle,
    MappedWin16,
    AllocationFailed,
}

/// Fields consumed from `OPENFILENAME16` after its segmented pointers have been resolved by the
/// caller. `None` means the corresponding Win32 pointer is null.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenFileName16 {
    pub hwnd_owner: u16,
    pub filter: Option<usize>,
    pub custom_filter: Option<usize>,
    pub max_custom_filter: u32,
    pub filter_index: u32,
    pub file: Option<usize>,
    pub max_file: u32,
    pub file_title: Option<usize>,
    pub max_file_title: u32,
    pub initial_dir: Option<usize>,
    pub title: Option<usize>,
    pub flags: u32,
    pub file_offset: u16,
    pub file_extension: u16,
    pub default_extension: Option<usize>,
    pub segmented_struct_address: u32,
}

/// Deterministic values initialized in Wine's temporary `OPENFILENAMEA` structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenFileName32Fields {
    pub hwnd_owner: u32,
    pub filter: Option<usize>,
    pub custom_filter: Option<usize>,
    pub max_custom_filter: u32,
    pub filter_index: u32,
    pub file: Option<usize>,
    pub max_file: u32,
    pub file_title: Option<usize>,
    pub max_file_title: u32,
    pub initial_dir: Option<usize>,
    pub title: Option<usize>,
    pub flags: u32,
    pub file_offset: u16,
    pub file_extension: u16,
    pub default_extension: Option<usize>,
    pub custom_data: u32,
    pub hook: FileDialogHook,
    pub template_handle_enabled: bool,
}

impl OpenFileName16 {
    /// Reproduces the `OPENFILENAME16` to `OPENFILENAMEA` assignments shared by the open and
    /// save wrappers. `template_converted` indicates that `convert_dialog` succeeded, and
    /// `hook_allocation_succeeded` records whether the Win16 hook thunk could be allocated.
    pub fn to_32_fields(
        self,
        template_converted: bool,
        hook_allocation_succeeded: bool,
    ) -> OpenFileName32Fields {
        let hook = if self.flags & OFN_ENABLEHOOK == 0 {
            FileDialogHook::DummyLegacyStyle
        } else if hook_allocation_succeeded {
            FileDialogHook::MappedWin16
        } else {
            FileDialogHook::AllocationFailed
        };
        let mut flags = (self.flags & !OFN_ENABLETEMPLATE) | OFN_ENABLEHOOK;
        if self.flags & OFN_ENABLETEMPLATE != 0 && template_converted {
            flags |= OFN_ENABLETEMPLATEHANDLE;
        }
        let template_handle_enabled = flags & OFN_ENABLETEMPLATEHANDLE != 0;
        OpenFileName32Fields {
            hwnd_owner: u32::from(self.hwnd_owner),
            filter: self.filter,
            custom_filter: self.custom_filter,
            max_custom_filter: self.max_custom_filter,
            filter_index: self.filter_index,
            file: self.file,
            max_file: self.max_file,
            file_title: self.file_title,
            max_file_title: self.max_file_title,
            initial_dir: self.initial_dir,
            title: self.title,
            flags,
            file_offset: self.file_offset,
            file_extension: self.file_extension,
            default_extension: self.default_extension,
            custom_data: self.segmented_struct_address,
            hook,
            template_handle_enabled,
        }
    }

    /// Wine writes these three returned fields to the original structure only after success.
    pub fn apply_success(&mut self, returned: OpenFileName32Fields) {
        self.filter_index = returned.filter_index;
        self.file_offset = returned.file_offset;
        self.file_extension = returned.file_extension;
    }
}
