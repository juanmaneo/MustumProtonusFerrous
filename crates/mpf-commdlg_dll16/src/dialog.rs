/// `FINDREPLACE` event flags from `commdlg.h`.
pub const FR_DOWN: u32 = 0x0000_0001;
pub const FR_WHOLEWORD: u32 = 0x0000_0002;
pub const FR_MATCHCASE: u32 = 0x0000_0004;
pub const FR_FINDNEXT: u32 = 0x0000_0008;
pub const FR_REPLACE: u32 = 0x0000_0010;
pub const FR_REPLACEALL: u32 = 0x0000_0020;
pub const FR_DIALOGTERM: u32 = 0x0000_0040;

const FR_COMMAND_FLAGS: u32 = FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL | FR_DIALOGTERM;

/// Applies the common flag reset performed by both `FINDDLG_WMInitDialog` and
/// `REPLACEDLG_WMInitDialog`.
pub fn find_init_flags(flags: u32) -> u32 {
    flags & !FR_COMMAND_FLAGS
}

/// The command IDs represented semantically, independent of the Win16 dialog resource IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogCommand {
    FindNext,
    Replace,
    ReplaceAll,
    Cancel,
    Help,
    Other,
}

/// The find/replace notification sent to the owner window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindReplaceNotification {
    FindNext,
    Replace,
    ReplaceAll,
    DialogTerm,
}

/// Observable behavior of one dialog command, excluding actual window/message API calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogCommandOutcome {
    pub handled: bool,
    pub flags: u32,
    pub notification: Option<FindReplaceNotification>,
    pub destroy_window: bool,
    pub send_help_message: bool,
}

fn outcome(
    handled: bool,
    flags: u32,
    notification: Option<FindReplaceNotification>,
    destroy_window: bool,
    send_help_message: bool,
) -> DialogCommandOutcome {
    DialogCommandOutcome {
        handled,
        flags,
        notification,
        destroy_window,
        send_help_message,
    }
}

/// Models the `FINDDLG_WMCommand` state changes. `checked_down`, `checked_whole_word`, and
/// `checked_match_case` are the values read from the corresponding controls for `FindNext`.
pub fn find_command(
    flags: u32,
    command: DialogCommand,
    checked_down: bool,
    checked_whole_word: bool,
    checked_match_case: bool,
) -> DialogCommandOutcome {
    match command {
        DialogCommand::FindNext => {
            let mut updated = flags;
            updated = set_bit(updated, FR_DOWN, checked_down);
            updated = set_bit(updated, FR_WHOLEWORD, checked_whole_word);
            updated = set_bit(updated, FR_MATCHCASE, checked_match_case);
            updated &= !(FR_REPLACE | FR_REPLACEALL | FR_DIALOGTERM);
            updated |= FR_FINDNEXT;
            outcome(
                true,
                updated,
                Some(FindReplaceNotification::FindNext),
                false,
                false,
            )
        }
        DialogCommand::Cancel => {
            let updated = (flags & !(FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL)) | FR_DIALOGTERM;
            outcome(
                true,
                updated,
                Some(FindReplaceNotification::DialogTerm),
                true,
                false,
            )
        }
        DialogCommand::Help => outcome(true, flags, None, false, true),
        DialogCommand::Replace | DialogCommand::ReplaceAll | DialogCommand::Other => {
            outcome(false, flags, None, false, false)
        }
    }
}

/// Applies the common reset performed by `REPLACEDLG_WMInitDialog`.
pub fn replace_init_flags(flags: u32) -> u32 {
    find_init_flags(flags)
}

/// Models `REPLACEDLG_WMCommand`; all three action buttons copy the checkbox state into flags.
pub fn replace_command(
    flags: u32,
    command: DialogCommand,
    checked_whole_word: bool,
    checked_match_case: bool,
) -> DialogCommandOutcome {
    match command {
        DialogCommand::FindNext => replace_action(
            flags,
            checked_whole_word,
            checked_match_case,
            FR_REPLACE | FR_REPLACEALL | FR_DIALOGTERM,
            FR_FINDNEXT,
            FindReplaceNotification::FindNext,
        ),
        DialogCommand::Replace => replace_action(
            flags,
            checked_whole_word,
            checked_match_case,
            FR_FINDNEXT | FR_REPLACEALL | FR_DIALOGTERM,
            FR_REPLACE,
            FindReplaceNotification::Replace,
        ),
        DialogCommand::ReplaceAll => replace_action(
            flags,
            checked_whole_word,
            checked_match_case,
            FR_FINDNEXT | FR_REPLACE | FR_DIALOGTERM,
            FR_REPLACEALL,
            FindReplaceNotification::ReplaceAll,
        ),
        DialogCommand::Cancel => {
            let updated = (flags & !(FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL)) | FR_DIALOGTERM;
            outcome(
                true,
                updated,
                Some(FindReplaceNotification::DialogTerm),
                true,
                false,
            )
        }
        DialogCommand::Help => outcome(true, flags, None, false, true),
        DialogCommand::Other => outcome(false, flags, None, false, false),
    }
}

fn replace_action(
    flags: u32,
    checked_whole_word: bool,
    checked_match_case: bool,
    clear: u32,
    set: u32,
    notification: FindReplaceNotification,
) -> DialogCommandOutcome {
    let mut updated = flags;
    updated = set_bit(updated, FR_WHOLEWORD, checked_whole_word);
    updated = set_bit(updated, FR_MATCHCASE, checked_match_case);
    updated = (updated & !clear) | set;
    outcome(true, updated, Some(notification), false, false)
}

fn set_bit(value: u32, bit: u32, enabled: bool) -> u32 {
    if enabled {
        value | bit
    } else {
        value & !bit
    }
}

/// Messages relevant to `PrintSetupDlgProc16`'s deterministic branches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintSetupMessage {
    InitDialog,
    CommandOk,
    CommandCancel,
    OtherCommand,
    OtherMessage,
}

/// Result/action of the corresponding `PrintSetupDlgProc16` branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintSetupOutcome {
    pub return_value: bool,
    pub show_window: bool,
    pub end_dialog: Option<bool>,
}

/// Models the Win32-call-independent branch behavior in `PrintSetupDlgProc16`.
pub fn print_setup_message(message: PrintSetupMessage) -> PrintSetupOutcome {
    match message {
        PrintSetupMessage::InitDialog => PrintSetupOutcome {
            return_value: true,
            show_window: true,
            end_dialog: None,
        },
        PrintSetupMessage::CommandOk => PrintSetupOutcome {
            return_value: true,
            show_window: false,
            end_dialog: Some(true),
        },
        PrintSetupMessage::CommandCancel => PrintSetupOutcome {
            return_value: true,
            show_window: false,
            end_dialog: Some(false),
        },
        PrintSetupMessage::OtherCommand | PrintSetupMessage::OtherMessage => PrintSetupOutcome {
            return_value: false,
            show_window: false,
            end_dialog: None,
        },
    }
}
