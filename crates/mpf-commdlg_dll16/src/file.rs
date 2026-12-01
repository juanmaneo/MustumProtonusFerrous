/// Win16 open-file flags used by the wrapper.
pub const OFN_ENABLEHOOK: u32 = 0x0000_0020;
pub const OFN_ENABLETEMPLATE: u32 = 0x0000_0040;
pub const OFN_ENABLETEMPLATEHANDLE: u32 = 0x0000_0080;

const WM_SETTEXT: u16 = 0x000c;
const WM_GETTEXT: u16 = 0x000d;
const WM_ACTIVATE: u16 = 0x0006;
const WM_VKEYTOITEM: u16 = 0x002e;
const WM_CHARTOITEM: u16 = 0x002f;
const WM_INITDIALOG: u16 = 0x0110;
const WM_COMMAND: u16 = 0x0111;
const WM_HSCROLL: u16 = 0x0114;
const WM_VSCROLL: u16 = 0x0115;
const WM_CTLCOLOR: u16 = 0x0019;
const WM_WININICHANGE: u16 = 0x001a;
const WM_DEVMODECHANGE: u16 = 0x001b;
const WM_CTLCOLORMSGBOX: u16 = 0x0132;
const WM_CTLCOLOREDIT: u16 = 0x0133;
const WM_CTLCOLORLISTBOX: u16 = 0x0134;
const WM_CTLCOLORBTN: u16 = 0x0135;
const WM_CTLCOLORDLG: u16 = 0x0136;
const WM_CTLCOLORSCROLLBAR: u16 = 0x0137;
const WM_CTLCOLORSTATIC: u16 = 0x0138;
const WM_NOTIFY: u16 = 0x004e;
const WM_PARENTNOTIFY: u16 = 0x0210;
const WM_ASKCBFORMATNAME: u16 = 0x030c;
const WM_CREATE: u16 = 0x0001;
const WM_DESTROY: u16 = 0x0002;

/// The scalar arguments delivered to the Win16 file-dialog hook after Wine's message adaptation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHookCall16 {
    pub message: u16,
    pub wparam: u16,
    pub lparam: u32,
}

fn low_word(value: u32) -> u32 {
    value & 0xffff
}

fn high_word(value: u32) -> u32 {
    value >> 16
}

/// `MAKELPARAM(low, high)` over 32-bit values, keeping only each 16-bit half.
fn make_lparam(low: u32, high: u32) -> u32 {
    low_word(low) | (low_word(high) << 16)
}

/// Adapts the `call_hook_proc` message branches that do not require translating nested structures.
///
/// `map_segment` supplies Wine's `MapLS` operation for the LPARAM-pointer branches. The callback
/// itself, segmented pointer lifetime, and other branches that marshal structures remain outside
/// this model. `custom_data` is `OPENFILENAMEA::lCustData`, forwarded for `WM_INITDIALOG`.
/// The Win16 hook receives `wparam` and the message in 16 bits, so the result is truncated to them.
pub fn file_hook_call16(
    message: u16,
    wparam: u32,
    lparam: usize,
    custom_data: u32,
    mut map_segment: impl FnMut(usize) -> u32,
) -> FileHookCall16 {
    let lparam32 = lparam as u32;
    let (message, wparam, lparam) = match message {
        WM_GETTEXT | WM_ASKCBFORMATNAME => (message, wparam.min(0xff80), map_segment(lparam)),
        WM_NOTIFY | WM_SETTEXT | WM_WININICHANGE | WM_DEVMODECHANGE => {
            (message, wparam, map_segment(lparam))
        }
        WM_ACTIVATE | WM_CHARTOITEM | WM_COMMAND | WM_VKEYTOITEM => {
            (message, wparam, make_lparam(lparam32, high_word(wparam)))
        }
        WM_HSCROLL | WM_VSCROLL => (message, wparam, make_lparam(high_word(wparam), lparam32)),
        WM_CTLCOLORMSGBOX | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN
        | WM_CTLCOLORDLG | WM_CTLCOLORSCROLLBAR | WM_CTLCOLORSTATIC => (
            WM_CTLCOLOR,
            wparam,
            make_lparam(lparam32, u32::from(message - WM_CTLCOLORMSGBOX)),
        ),
        WM_PARENTNOTIFY
            if low_word(wparam) == u32::from(WM_CREATE)
                || low_word(wparam) == u32::from(WM_DESTROY) =>
        {
            (message, wparam, make_lparam(lparam32, high_word(wparam)))
        }
        WM_INITDIALOG => (message, wparam, custom_data),
        _ => (message, wparam, lparam32),
    };

    FileHookCall16 {
        message,
        wparam: low_word(wparam) as u16,
        lparam,
    }
}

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
