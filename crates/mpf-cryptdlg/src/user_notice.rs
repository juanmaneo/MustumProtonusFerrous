use crate::fill::{fits, Fill};

const INDENT: &str = "     ";
const NOTICE_REFERENCE: &str = "Notice Reference";
const ORGANIZATION: &str = "Organization=";
const NOTICE_NUMBER: &str = "Notice Number=";
const NOTICE_TEXT: &str = "Notice Text=";

/// Decoded notice-reference data used by Wine's user-notice formatter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeReference {
    /// Organization name, stored as the narrow string from the decoded ASN.1 value.
    pub organization: String,
    /// Number of notice numbers to emit. Wine formats them as `1..=count`.
    pub notice_number_count: usize,
}

/// Formats an already-decoded policy qualifier user notice.
///
/// This ports the formatting stage of Wine's `CRYPT_FormatUserNotice`; ASN.1
/// decoding is not included. Capacities are measured in UTF-16 code units and
/// include the terminating NUL, matching Wine's `pcchStr` contract.
///
/// # Examples
///
/// ```
/// use mpf_cryptdlg::user_notice::format_user_notice;
///
/// let formatted = format_user_notice(None, Some("Terms"), false, Some(20));
/// assert_eq!(formatted.text.as_deref(), Some("Notice Text=Terms, "));
/// ```
#[must_use]
pub fn format_user_notice(
    notice_reference: Option<&NoticeReference>,
    display_text: Option<&str>,
    multi_line: bool,
    capacity: Option<usize>,
) -> Fill {
    let mut chars_needed = 1;
    let mut text = String::new();
    let separator = if multi_line { "\r\n" } else { ", " };
    let heading_separator = if multi_line { ":\r\n" } else { ": " };

    if let Some(reference) = notice_reference {
        if multi_line {
            append_segment(&mut text, &mut chars_needed, capacity, &INDENT.repeat(3));
        }
        append_segment(&mut text, &mut chars_needed, capacity, NOTICE_REFERENCE);
        append_segment(&mut text, &mut chars_needed, capacity, heading_separator);
        if multi_line {
            append_segment(&mut text, &mut chars_needed, capacity, &INDENT.repeat(4));
        }
        append_segment(&mut text, &mut chars_needed, capacity, ORGANIZATION);
        let organization = reference
            .organization
            .bytes()
            .map(char::from)
            .collect::<String>();
        append_segment(&mut text, &mut chars_needed, capacity, &organization);
        append_segment(&mut text, &mut chars_needed, capacity, separator);

        for notice_number in 1..=reference.notice_number_count {
            if multi_line {
                append_segment(&mut text, &mut chars_needed, capacity, &INDENT.repeat(4));
            }
            append_segment(&mut text, &mut chars_needed, capacity, NOTICE_NUMBER);
            let number_text = notice_number.to_string();
            append_segment(&mut text, &mut chars_needed, capacity, &number_text);
            append_segment(&mut text, &mut chars_needed, capacity, separator);
        }
    }

    if let Some(notice_text) = display_text {
        if multi_line {
            append_segment(&mut text, &mut chars_needed, capacity, &INDENT.repeat(3));
        }
        append_segment(&mut text, &mut chars_needed, capacity, NOTICE_TEXT);
        append_segment(&mut text, &mut chars_needed, capacity, notice_text);
        append_segment(&mut text, &mut chars_needed, capacity, separator);
    }

    Fill {
        success: fits(capacity, chars_needed),
        chars_needed,
        text: capacity.map(|_| text),
    }
}

fn append_segment(
    text: &mut String,
    chars_needed: &mut usize,
    capacity: Option<usize>,
    segment: &str,
) {
    *chars_needed += segment.encode_utf16().count();
    if capacity.is_some() && fits(capacity, *chars_needed) {
        text.push_str(segment);
    }
}
