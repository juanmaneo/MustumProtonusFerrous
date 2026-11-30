//! Boundary checks for the source-derived model, including cases beyond the direct branch vectors.

use super::*;

#[test]
fn file_dialog_templates_and_hooks_follow_independent_flag_paths() {
    let plain = OpenFileName16 {
        flags: 0x8000_0000,
        ..OpenFileName16::default()
    };
    let converted = plain.to_32_fields(false, false);
    assert_eq!(converted.flags, 0x8000_0000 | OFN_ENABLEHOOK);
    assert_eq!(converted.hook, FileDialogHook::DummyLegacyStyle);
    assert!(!converted.template_handle_enabled);

    let template_without_resource = OpenFileName16 {
        flags: OFN_ENABLETEMPLATE,
        ..OpenFileName16::default()
    }
    .to_32_fields(false, true);
    assert_eq!(template_without_resource.flags, OFN_ENABLEHOOK);
    assert!(!template_without_resource.template_handle_enabled);

    let hook_failure = OpenFileName16 {
        flags: OFN_ENABLEHOOK,
        ..OpenFileName16::default()
    }
    .to_32_fields(false, false);
    assert_eq!(hook_failure.hook, FileDialogHook::AllocationFailed);
}

#[test]
fn find_replace_unhandled_and_help_commands_do_not_mutate_flags() {
    let flags = FR_DOWN | FR_FINDNEXT | 0x4000_0000;
    let unknown = find_command(flags, DialogCommand::Other, true, true, true);
    assert!(!unknown.handled);
    assert_eq!(unknown.flags, flags);

    let help = replace_command(flags, DialogCommand::Help, true, true);
    assert!(help.handled);
    assert!(help.send_help_message);
    assert_eq!(help.flags, flags);
}

#[test]
fn logfont_face_name_is_bounded_and_always_nul_terminated() {
    let input = LogFont16 {
        face_name: [b'F'; LF_FACESIZE],
        ..LogFont16::default()
    };
    let converted = copy_logfont16_to_32(&input);
    assert_eq!(
        &converted.face_name[..LF_FACESIZE - 1],
        &[b'F'; LF_FACESIZE - 1]
    );
    assert_eq!(converted.face_name[LF_FACESIZE - 1], 0);
}

#[test]
fn fixed_stub_procedures_and_font_enumerators_keep_their_c_returns() {
    assert!(!stub_dialog_proc(0xffff, 0xffff, 0xffff, isize::MIN));
    assert_eq!(font_enum_proc(u32::MAX, u32::MAX, u16::MAX, isize::MAX), 0);
}

#[test]
fn rect32_to_16_preserves_win16_low_word_truncation_for_each_coordinate() {
    let converted = Rect16::from(Rect32 {
        left: 0x1_8001,
        top: -0x1_8002,
        right: i32::MAX,
        bottom: i32::MIN,
    });

    assert_eq!(
        converted,
        Rect16 {
            left: -32767,
            top: 32766,
            right: -1,
            bottom: 0,
        },
        "RECT32 coordinates should truncate to their Win16 low-word representation"
    );
}

#[test]
fn minmaxinfo32_to_16_truncates_each_point_coordinate() {
    let converted = MinMaxInfo16::from(MinMaxInfo32 {
        reserved: Point32 {
            x: 0x1_0001,
            y: -0x1_0002,
        },
        max_size: Point32 {
            x: i32::MAX,
            y: i32::MIN,
        },
        max_position: Point32 {
            x: 0x7fff,
            y: -0x8000,
        },
        min_track_size: Point32 {
            x: 0x1_ffff,
            y: -0x1_0001,
        },
        max_track_size: Point32 { x: -1, y: 0 },
    });

    assert_eq!(
        converted,
        MinMaxInfo16 {
            reserved: Point16 { x: 1, y: -2 },
            max_size: Point16 { x: -1, y: 0 },
            max_position: Point16 {
                x: i16::MAX,
                y: i16::MIN
            },
            min_track_size: Point16 { x: -1, y: -1 },
            max_track_size: Point16 { x: -1, y: 0 },
        },
        "MINMAXINFO point coordinates should truncate independently to Win16 widths"
    );
}

#[test]
fn print_dialog_invalid_size_subtraction_uses_dword_wrapping() {
    assert_eq!(print_dialog_struct_size(0, 1, 0), u32::MAX);
}
