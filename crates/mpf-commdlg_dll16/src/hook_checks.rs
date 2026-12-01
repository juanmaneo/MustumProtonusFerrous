//! Checks for the `call_hook_proc` message adaptation in Wine 11.22's `filedlg.c`, derived from
//! the source's per-message branches. Message numbers are the Win32 `WM_*` values.

use super::*;

const WM_CREATE: u16 = 0x0001;
const WM_GETTEXT: u16 = 0x000d;
const WM_SETTEXT: u16 = 0x000c;
const WM_NOTIFY: u16 = 0x004e;
const WM_WININICHANGE: u16 = 0x001a;
const WM_DEVMODECHANGE: u16 = 0x001b;
const WM_ASKCBFORMATNAME: u16 = 0x030c;
const WM_COMMAND: u16 = 0x0111;
const WM_HSCROLL: u16 = 0x0114;
const WM_VSCROLL: u16 = 0x0115;
const WM_INITDIALOG: u16 = 0x0110;
const WM_CTLCOLOR: u16 = 0x0019;
const WM_CTLCOLORMSGBOX: u16 = 0x0132;
const WM_CTLCOLORSTATIC: u16 = 0x0138;
const WM_PARENTNOTIFY: u16 = 0x0210;
const WM_LBUTTONDOWN: u16 = 0x0201;

fn unmapped(_: usize) -> u32 {
    0
}

#[test]
fn get_text_and_ask_cbformatname_clamp_wparam_and_map_lparam() {
    for message in [WM_GETTEXT, WM_ASKCBFORMATNAME] {
        let mut mapped = Vec::new();
        let call = file_hook_call16(message, 0xffff_ffff, 0x1234, 0, |p| {
            mapped.push(p);
            0x9000
        });
        assert_eq!(
            call,
            FileHookCall16 {
                message,
                wparam: 0xff80,
                lparam: 0x9000,
            },
            "message {message:#06x} should clamp wparam to 0xff80 and pass MapLS result"
        );
        assert_eq!(
            mapped,
            [0x1234],
            "message {message:#06x} should map lparam once"
        );
    }
}

#[test]
fn pointer_messages_map_lparam_and_keep_wparam() {
    for message in [WM_NOTIFY, WM_SETTEXT, WM_WININICHANGE, WM_DEVMODECHANGE] {
        let mut mapped = Vec::new();
        let call = file_hook_call16(message, 0x0007_0001, 0x5678, 0, |p| {
            mapped.push(p);
            0x8000
        });
        assert_eq!(
            call,
            FileHookCall16 {
                message,
                wparam: 0x0001,
                lparam: 0x8000,
            },
            "message {message:#06x} should keep wparam and use the mapped pointer"
        );
        assert_eq!(mapped, [0x5678]);
    }
}

#[test]
fn command_packs_control_handle_with_high_wparam_word() {
    let call = file_hook_call16(WM_COMMAND, 0xabcd_0001, 0x1_2345, 0, unmapped);
    assert_eq!(
        call,
        FileHookCall16 {
            message: WM_COMMAND,
            wparam: 0x0001,
            lparam: 0xabcd_2345,
        },
        "WM_COMMAND lparam should be MAKELPARAM(control low word, wparam high word)"
    );
}

#[test]
fn scroll_packs_high_wparam_word_with_control_handle() {
    let call = file_hook_call16(WM_HSCROLL, 0x1234_0000, 0x0042, 0, unmapped);
    assert_eq!(
        call.lparam, 0x0042_1234,
        "WM_HSCROLL lparam should be MAKELPARAM(wparam high word, control low word)"
    );
    let vertical = file_hook_call16(WM_VSCROLL, 0x1234_0000, 0x0042, 0, unmapped);
    assert_eq!(
        vertical.lparam, call.lparam,
        "WM_VSCROLL should use the same lparam packing as WM_HSCROLL"
    );
    assert_eq!(vertical.message, WM_VSCROLL);
}

#[test]
fn ctlcolor_messages_become_wm_ctlcolor_with_control_type() {
    let msgbox = file_hook_call16(WM_CTLCOLORMSGBOX, 0x0002, 0x7777, 0, unmapped);
    assert_eq!(
        msgbox,
        FileHookCall16 {
            message: WM_CTLCOLOR,
            wparam: 0x0002,
            lparam: 0x0000_7777,
        },
        "WM_CTLCOLORMSGBOX should map to control type 0"
    );

    let static_ctl = file_hook_call16(WM_CTLCOLORSTATIC, 0x0002, 0x7777, 0, unmapped);
    assert_eq!(static_ctl.message, WM_CTLCOLOR);
    assert_eq!(
        static_ctl.lparam, 0x0006_7777,
        "WM_CTLCOLORSTATIC should map to control type 6 (offset from WM_CTLCOLORMSGBOX)"
    );
}

#[test]
fn parentnotify_packs_handle_only_for_create_and_destroy() {
    let created = file_hook_call16(WM_PARENTNOTIFY, 0x0007_0001, 0x1_2345, 0, unmapped);
    assert_eq!(
        created.lparam, 0x0007_2345,
        "WM_PARENTNOTIFY with WM_CREATE should pack the child handle with wparam high word"
    );

    let other = file_hook_call16(WM_PARENTNOTIFY, 0x0007_0201, 0x1_2345, 0, unmapped);
    assert_eq!(
        other,
        FileHookCall16 {
            message: WM_PARENTNOTIFY,
            wparam: 0x0201,
            lparam: 0x0001_2345,
        },
        "WM_PARENTNOTIFY for other events should pass lparam through unchanged"
    );
    assert_eq!(other.wparam, WM_LBUTTONDOWN);
}

#[test]
fn initdialog_forwards_custom_data_as_lparam() {
    let call = file_hook_call16(WM_INITDIALOG, 0x0003, 0xdead_beef, 0x1234_5678, unmapped);
    assert_eq!(
        call,
        FileHookCall16 {
            message: WM_INITDIALOG,
            wparam: 0x0003,
            lparam: 0x1234_5678,
        },
        "WM_INITDIALOG lparam should be OPENFILENAMEA::lCustData"
    );
}

#[test]
fn unhandled_message_passes_arguments_through_without_mapping() {
    let mut mapped = Vec::new();
    let call = file_hook_call16(WM_CREATE, 0x0001_0002, 0x1_0003, 0, |p| {
        mapped.push(p);
        0
    });
    assert_eq!(
        call,
        FileHookCall16 {
            message: WM_CREATE,
            wparam: 0x0002,
            lparam: 0x1_0003,
        },
        "unhandled messages should pass lparam through unchanged and truncate wparam to 16 bits"
    );
    assert!(mapped.is_empty(), "unhandled messages must not call MapLS");
}
