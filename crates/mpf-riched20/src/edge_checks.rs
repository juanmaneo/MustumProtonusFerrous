//! Expectations below are derived from the named Wine C routines, unless a Wine editor
//! test is explicitly cited. Tests of safety extensions are marked separately.
use crate::{
    charformat::*,
    keys,
    reader::{charset_to_codepage, Reader},
    rtf::*,
    rtf_char_to_hex,
    url::*,
    wordbreak::*,
    writer::*,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn tokens(input: &[u8]) -> Vec<crate::reader::Token> {
    let mut reader = Reader::new(input, false);
    let mut result = Vec::new();
    loop {
        let token = reader.next_token();
        if token.class == rtfEOF {
            break;
        }
        result.push(token);
    }
    result
}

#[test]
fn maps_ascii_boundaries_like_the_source_arithmetic() {
    assert_eq!(rtf_char_to_hex(0), -87);
    assert_eq!(rtf_char_to_hex(b'G'), 16);
    assert_eq!(rtf_char_to_hex(b'z'), 35);
}

#[test]
fn complete_lookup_table_and_first_duplicate() {
    // reader.c: rtfKey, Lookup, Hash. Every entry is exercised; caps has two meanings.
    assert_eq!(keys::KEYS.len(), 691);
    for &(name, major, minor) in keys::KEYS {
        let expected = if name == "caps" {
            (rtfCharAttr, rtfAllCaps)
        } else {
            (major, minor)
        };
        assert_eq!(keys::lookup(name), Some(expected));
        let input = format!("\\{name} ");
        let token = Reader::new(input.as_bytes(), false).next_token();
        assert_eq!(
            (token.class, token.major, token.minor),
            (rtfControl, expected.0, expected.1),
            "{name}"
        );
    }
    assert_eq!(keys::lookup("RTF"), None);
    assert_eq!(keys::lookup("notacontrol"), None);
    assert_eq!(keys::hash(b"rtf"), 332);
    assert_eq!(keys::hash(b"rtf\0ignored"), 332);
    assert_eq!(keys::hash(&[255]), -1);
    assert_eq!(keys::hash(b""), 0);
}

#[test]
fn tokenizer_groups_parameters_and_delimiters() {
    // reader.c _RTFGetToken2: a space is consumed, all other delimiters are pushed.
    let ts = tokens(b"{\\rtf1\\b-12 A\\i0!\\unknown42?}");
    let rows: Vec<_> = ts
        .iter()
        .map(|t| {
            (
                t.class,
                t.major,
                t.minor,
                t.parameter,
                t.spelling.as_slice(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            (rtfGroup, rtfBeginGroup, -1, rtfNoParam, b"{".as_slice()),
            (rtfControl, rtfVersion, -1, 1, b"\\rtf1"),
            (rtfControl, rtfCharAttr, rtfBold, -12, b"\\b-12"),
            (rtfText, 65, -1, rtfNoParam, b"A"),
            (rtfControl, rtfCharAttr, rtfItalic, 0, b"\\i0"),
            (rtfText, 33, -1, rtfNoParam, b"!"),
            (rtfUnknown, -1, -1, 42, b"\\unknown42"),
            (rtfText, 63, -1, rtfNoParam, b"?"),
            (rtfGroup, rtfEndGroup, -1, rtfNoParam, b"}"),
        ]
    );
    for input in [b"\\b".as_slice(), b"\\b-", b"\\b- "] {
        let t = Reader::new(input, false).next_token();
        assert_eq!(
            (t.class, t.major, t.minor, t.parameter),
            (rtfControl, rtfCharAttr, rtfBold, rtfNoParam)
        );
    }
    assert_eq!(Reader::new(b"\\b123", false).next_token().parameter, 123);
    // Defined safety extension for C signed integer overflow.
    assert_eq!(
        Reader::new(b"\\u4294967295", false).next_token().parameter,
        -1
    );
    assert_eq!(
        Reader::new(b"\\u-2147483648", false).next_token().parameter,
        i32::MIN
    );
    assert_eq!(tokens(b"\\b-x")[1].major, i32::from(b'x'));
    assert_eq!(tokens(b"\\$")[0].class, rtfUnknown);
}

#[test]
fn text_hex_escapes_and_special_symbols() {
    // reader.c _RTFGetToken2/RTFGetToken: escaped :{}\ are text; tabs are controls.
    let ts = tokens(b"\\:\\{\\}\\\\\\'e9\\'Af\t\\~\\_\\-\\*\\\n\\\r");
    assert_eq!(
        ts[..6].iter().map(|t| t.major).collect::<Vec<_>>(),
        vec![58, 123, 125, 92, 233, 175]
    );
    assert_eq!((ts[6].major, ts[6].minor), (rtfSpecialChar, rtfTab));
    for t in &ts[7..] {
        assert_eq!(t.class, rtfControl);
    }
    assert_eq!(ts[11].minor, rtfPar);
    assert_eq!(ts[12].minor, rtfPar);
    assert!(tokens(b"\r\n\\'00\\'0a\\'0D").is_empty());
    for value in 0u8..=255 {
        let input = format!("\\'{value:02x}");
        let t = Reader::new(input.as_bytes(), false).next_token();
        if matches!(value, 0 | 10 | 13) {
            assert_eq!(t.class, rtfEOF);
        } else {
            assert_eq!((t.class, t.major), (rtfText, i32::from(value)));
        }
    }
}

#[test]
fn malformed_hex_stops_and_eof_is_sticky() {
    // reader.c _RTFGetToken2 sets dwError=-14 and rtfEOF for malformed hex.
    for input in [b"\\'".as_slice(), b"\\'a", b"\\'xzignored", b"\\'0gignored"] {
        let mut r = Reader::new(input, false);
        let token = r.next_token();
        assert_eq!(token.class, rtfEOF);
        assert_eq!(r.error(), -14);
        let pos = r.position();
        assert_eq!(r.next_token(), token);
        assert_eq!(r.position(), pos);
        assert!(!r.unget_token());
    }
    let mut r = Reader::new(b"\\", false);
    assert_eq!(r.next_token().class, rtfUnknown);
    assert_eq!(r.next_token().class, rtfEOF);
    assert_eq!(r.error(), 0);
    assert_eq!(Reader::new(b"", false).next_token().class, rtfEOF);
}

#[test]
fn raw_nul_matches_streamin_editor_test() {
    // tests/editor.c test_EM_STREAMIN, streamText3/4: embedded NUL becomes a space.
    let text: Vec<u8> = tokens(b"{\\rtf1\\ansi{Th\0is is a test}}")
        .into_iter()
        .filter(|t| t.class == rtfText)
        .map(|t| t.major as u8)
        .collect();
    assert_eq!(text, b"Th is is a test");
    // Same ordinary text as streamText0 in test_EM_STREAMIN.
    let text: Vec<u8> = tokens(b"{\\rtf1\\fi100\\li200\\rtlpar\\qr TestSomeText}")
        .into_iter()
        .filter(|t| t.class == rtfText)
        .map(|t| t.major as u8)
        .collect();
    assert_eq!(text, b"TestSomeText");
}

#[test]
fn plain_text_and_line_positions() {
    // reader.c GetChar: CRLF is one line ending; position counts read-ahead and EOF.
    let mut r = Reader::new(b"a\r\nb\rc\nd\0\\{}\t", true);
    let expected = [
        (97, (1, 1)),
        (13, (1, 2)),
        (10, (1, 3)),
        (98, (2, 1)),
        (13, (2, 2)),
        (99, (3, 1)),
        (10, (3, 2)),
        (100, (4, 1)),
        (32, (4, 2)),
        (92, (4, 3)),
        (123, (4, 4)),
        (125, (4, 5)),
        (9, (4, 6)),
    ];
    assert_eq!(r.position(), (0, 0));
    for (major, pos) in expected {
        let token = r.next_token();
        assert_eq!((token.class, token.major, token.minor), (rtfText, major, 0));
        assert!(token.spelling.is_empty());
        assert_eq!(r.position(), pos);
        assert!(!r.unget_token());
    }
    assert_eq!(r.next_token().class, rtfEOF);
    assert_eq!(r.position(), (4, 7));
    let mut r = Reader::new(b"\\b!", false);
    r.next_token();
    assert_eq!(r.position(), (1, 3));
    r.next_token();
    assert_eq!(r.position(), (1, 3));
    let mut r = Reader::new(b"\n", true);
    r.next_token();
    r.next_token();
    assert_eq!(r.position(), (2, 1));
}

#[test]
fn pushback_and_nested_skip() {
    // reader.c RTFUngetToken and RTFSkipGroup; invalid pushback is a safe API extension.
    let mut r = Reader::new(b"{a{b}c}z", false);
    assert!(!r.unget_token());
    let open = r.next_token();
    assert!(r.unget_token());
    assert!(!r.unget_token());
    assert_eq!(r.next_token(), open);
    let close = r.skip_group();
    assert_eq!((close.class, close.major), (rtfGroup, rtfEndGroup));
    assert!(r.unget_token());
    assert_eq!(r.next_token(), close);
    assert_eq!(r.next_token().major, 122);
    assert_eq!(r.skip_group().class, rtfEOF);
    let mut r = Reader::new(b"{unfinished", false);
    r.next_token();
    assert_eq!(r.skip_group().class, rtfEOF);
}

#[test]
fn long_controls_are_not_a_fixed_buffer_overflow() {
    // Safe extension to reader.c's rtfBufSiz=1024 fixed spelling buffer.
    let input = format!("\\{}12!", "a".repeat(4096));
    let ts = tokens(input.as_bytes());
    assert_eq!(
        (ts[0].class, ts[0].parameter, ts[0].spelling.len()),
        (rtfUnknown, 12, 4099)
    );
    assert_eq!(ts[1].major, 33);
}

#[test]
fn fixed_charset_mappings() {
    // reader.c RTFCharSetToCodePage, constants from include/wingdi.h and winnls.h.
    for (charset, cp) in [
        (0, 1252),
        (1, 0),
        (2, 42),
        (77, 2),
        (128, 932),
        (129, 949),
        (130, 1361),
        (134, 936),
        (136, 950),
        (161, 1253),
        (162, 1254),
        (163, 1258),
        (177, 1255),
        (178, 1256),
        (186, 1257),
        (204, 1251),
        (222, 874),
        (238, 1250),
        (255, 1),
        (-1, 0),
        (300, 0),
    ] {
        assert_eq!(charset_to_codepage(charset), cp);
    }
}

#[test]
fn word_space_is_not_windows_message_delimiter_classification() {
    // editor.h ME_IsWSpace is exactly 0 < ch <= 32. tests/editor.c
    // test_EM_FINDWORDBREAK_W expects FALSE for CR/LF at the WINDOW API, not this helper.
    for c in 0..=u16::MAX {
        assert_eq!(is_wspace(c), (1..=32).contains(&c));
    }
    // Shared expectations from test_EM_FINDWORDBREAK_W's delimiter_tests.
    for (c, want) in [
        (0x20, true),
        (0x61, false),
        (0xa0, false),
        (0x2000, false),
        (0x3000, false),
        (0xfffc, false),
    ] {
        assert_eq!(word_break(&[c], 0, 1, WB_ISDELIMITER), usize::from(want));
    }
    assert_eq!(word_break(&[], 0, 0, WB_ISDELIMITER), 0);
}

#[test]
fn word_navigation_and_buffer_rounding() {
    // string.c ME_WordBreakProc and ME_GetOptimalBuffer.
    let text = wide("  one  two ");
    for code in [WB_LEFT, WB_MOVEWORDLEFT] {
        for (start, end) in [(0, 0), (2, 0), (5, 2), (7, 2), (10, 7), (11, 7), (99, 7)] {
            assert_eq!(word_break(&text, start, text.len(), code), end);
        }
    }
    for code in [WB_RIGHT, WB_MOVEWORDRIGHT] {
        for (start, end) in [(0, 2), (2, 7), (5, 7), (7, 11), (11, 11), (99, 99)] {
            assert_eq!(word_break(&text, start, text.len(), code), end);
        }
    }
    assert_eq!(word_break(&text, 2, 4, WB_RIGHT), 4);
    assert_eq!(word_break(&text, 2, usize::MAX, 123), 0);
    for (len, size) in [(0, 128), (1, 128), (31, 128), (32, 192), (64, 256)] {
        assert_eq!(optimal_buffer(len), Some(size));
    }
    assert_eq!(optimal_buffer(usize::MAX), None);
    assert_eq!(optimal_buffer(usize::MAX / 2), None);
}

#[test]
fn url_prefixes_from_editor_tests() {
    // tests/editor.c test_EM_AUTOURLDETECT urls[], plus editor.c prefixes[].
    for (s, want) in [
        ("winehq.org", false),
        ("http://www.winehq.org", true),
        ("http//winehq.org", false),
        ("ww.winehq.org", false),
        ("www.winehq.org", true),
        ("ftp://192.168.1.1", true),
        ("ftp//192.168.1.1", false),
        ("mailto:your@email.com", true),
        ("prospero:prosperoserver", true),
        ("telnet:test", true),
        ("news:newserver", true),
        ("wais:waisserver", true),
        ("https:", true),
        ("gopher:", true),
        ("nntp:", true),
        ("file:", true),
        ("HTTP:", false),
        ("", false),
    ] {
        let text = wide(s);
        assert_eq!(is_candidate_url(&text, text.len()), want, "{s}");
    }
    assert!(!is_candidate_url(&wide("http:"), 4));
    assert!(is_candidate_url(&wide("http:"), usize::MAX));
}

#[test]
fn url_neutral_and_unicode_spaces() {
    // editor.c isurlneutral and tools/make_unicode's space categories/additions.
    for c in 0..=u16::MAX {
        assert_eq!(is_url_neutral(c), wide("!\"'(),-.:;<>?[]{}").contains(&c));
    }
    for c in [
        9, 10, 11, 12, 13, 32, 0x85, 0xa0, 0x1680, 0x2000, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f,
        0x3000,
    ] {
        assert!(is_unicode_space(c));
        assert_eq!(find_next_url_candidate(&[c]), None);
    }
    for c in [0, 8, 14, 0x180e, 0x200b, 0xfeff, 0xd800] {
        assert!(!is_unicode_space(c));
    }
}

#[test]
fn url_candidate_templates_from_editor_tests() {
    // tests/editor.c test_EM_AUTOURLDETECT templates_delim/non_delim/xten/neutral_delim.
    let url = "http://www.winehq.org";
    for delimiter in ["", "(", "\r", "---", "\"", "'", ":"] {
        let input = wide(&format!("{delimiter}{url}{delimiter} "));
        assert_eq!(
            find_next_url_candidate(&input),
            Some((delimiter.len(), delimiter.len() + url.len()))
        );
    }
    for delimiter in ["|", "*", "/", "+", "%", "#", "@", "\\", "_"] {
        let input = wide(&format!("{delimiter}{url} "));
        let (start, end) = find_next_url_candidate(&input).unwrap();
        assert!(!is_candidate_url(&input[start..end], end - start));
        let input = wide(&format!("{url}{delimiter} "));
        assert_eq!(find_next_url_candidate(&input), Some((0, url.len() + 1)));
    }
    for delimiter in [
        "-", "--", "!", "[", "]", "{", "}", "(", ")", "\"", ";", ":", "'", "?", "<", ">", ".", ",",
    ] {
        for suffix in ["Y", " "] {
            let input = wide(&format!("{url}{delimiter}{suffix} "));
            let end = if suffix == "Y" {
                url.len() + delimiter.len() + 1
            } else {
                url.len()
            };
            assert_eq!(find_next_url_candidate(&input), Some((0, end)));
        }
    }
}

#[test]
fn quoted_url_space_and_neutral_end_precedence() {
    // editor.c ME_FindNextURLCandidate: quoted > resets both end markers; CR always stops.
    for (text, span) in [
        ("", None),
        (" () ", None),
        ("abc", Some((0, 3))),
        ("<http:a b>", Some((1, 9))),
        ("<http:a b", Some((1, 7))),
        ("<http:a.. b", Some((1, 7))),
        ("<http:a  b>", Some((1, 10))),
        ("<http:a\rb>", Some((1, 7))),
        ("<http:a\nb>", Some((1, 9))),
        ("< http:a b>", Some((2, 8))),
        ("abc...", Some((0, 3))),
        ("<<http:a..>", Some((2, 10))),
        ("<a b c", Some((1, 2))),
    ] {
        assert_eq!(find_next_url_candidate(&wide(text)), span, "{text:?}");
    }
}
