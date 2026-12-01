//! Byte tokenizer from Wine `reader.c`: `RTFGetToken`, `_RTFGetToken2`, and `GetChar`.
use crate::{keys, rtf::*, rtf_char_to_hex};

/// A token and its source spelling (after the stream's NUL-to-space conversion).
/// Fields without meaning for the token class are -1; absent parameters use `rtfNoParam`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub class: i32,
    pub major: i32,
    pub minor: i32,
    pub parameter: i32,
    pub spelling: Vec<u8>,
}

impl Token {
    fn empty() -> Self {
        Self {
            class: rtfUnknown,
            major: -1,
            minor: -1,
            parameter: rtfNoParam,
            spelling: Vec::new(),
        }
    }
}

/// Stateful tokenizer. It does not interpret destinations or apply editor formatting.
#[derive(Debug)]
pub struct Reader<'a> {
    input: &'a [u8],
    offset: usize,
    plain_text: bool,
    pushed_char: Option<u8>,
    pushed_token: Option<Token>,
    current: Option<Token>,
    previous: Option<u8>,
    bump_line: bool,
    line: usize,
    column: usize,
    error: i32,
}

impl<'a> Reader<'a> {
    /// `plain_text` corresponds to `rtfFormat == SF_TEXT` (not a bitmask test).
    pub fn new(input: &'a [u8], plain_text: bool) -> Self {
        Self {
            input,
            offset: 0,
            plain_text,
            pushed_char: None,
            pushed_token: None,
            current: None,
            previous: None,
            bump_line: false,
            line: 0,
            column: 0,
            error: 0,
        }
    }

    /// Wine's `dwError`: zero normally, -14 for an incomplete/invalid hex escape.
    pub fn error(&self) -> i32 {
        self.error
    }

    /// Position of the last character read, including control-word lookahead and EOF.
    pub fn position(&self) -> (usize, usize) {
        (self.line, self.column)
    }

    fn get_char(&mut self, spelling: &mut Vec<u8>) -> Option<u8> {
        let c = self
            .input
            .get(self.offset)
            .copied()
            .map(|c| if c == 0 { b' ' } else { c });
        if let Some(c) = c {
            self.offset += 1;
            spelling.push(c);
        }
        if self.previous.is_none() {
            self.bump_line = true;
        }
        let mut old_bump = self.bump_line;
        self.bump_line = matches!(c, Some(b'\r' | b'\n'));
        if c == Some(b'\n') && self.previous == Some(b'\r') {
            old_bump = false;
        }
        self.column += 1;
        if old_bump {
            self.line += 1;
            self.column = 1;
        }
        self.previous = c;
        c
    }

    /// Reads one token, skipping literal CR/LF and hex-encoded CR/LF/NUL in RTF mode.
    /// EOF is sticky, including EOF caused by a malformed hex escape.
    pub fn next_token(&mut self) -> Token {
        if let Some(token) = &self.current {
            if token.class == rtfEOF {
                return token.clone();
            }
        }
        loop {
            let token = if self.plain_text {
                let mut token = Token::empty();
                if let Some(c) = self.get_char(&mut token.spelling) {
                    token.class = rtfText;
                    token.major = i32::from(c);
                } else {
                    token.class = rtfEOF;
                }
                token.minor = 0;
                token.spelling.clear();
                token
            } else if let Some(token) = self.pushed_token.take() {
                token
            } else {
                self.scan()
            };
            if !self.plain_text && token.class == rtfText && matches!(token.major, 0 | 10 | 13) {
                continue;
            }
            self.current = Some(token.clone());
            return token;
        }
    }

    /// Replays the current token once. Returns false before reading, at EOF, in plain-text
    /// mode, or when a token is already pushed (instead of C's diagnostic/overwrite).
    pub fn unget_token(&mut self) -> bool {
        if self.plain_text || self.pushed_token.is_some() {
            return false;
        }
        match &self.current {
            Some(token) if token.class != rtfEOF => {
                self.pushed_token = Some(token.clone());
                true
            }
            _ => false,
        }
    }

    /// Consumes nested groups through the current group's closing brace, or EOF.
    /// Call after reading the opening brace or a destination within that group.
    pub fn skip_group(&mut self) -> Token {
        let mut depth = 1usize;
        loop {
            let token = self.next_token();
            if token.class == rtfEOF {
                return token;
            }
            if token.class == rtfGroup {
                if token.major == rtfBeginGroup {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        return token;
                    }
                }
            }
        }
    }

    fn classify(token: &mut Token, end: usize) {
        if let Some((major, minor)) = std::str::from_utf8(&token.spelling[1..end])
            .ok()
            .and_then(keys::lookup)
        {
            token.class = rtfControl;
            token.major = major;
            token.minor = minor;
        }
    }

    fn scan(&mut self) -> Token {
        let mut token = Token::empty();
        let first = if let Some(c) = self.pushed_char.take() {
            token.spelling.push(c);
            Some(c)
        } else {
            self.get_char(&mut token.spelling)
        };
        let Some(c) = first else {
            token.class = rtfEOF;
            return token;
        };
        match c {
            b'{' | b'}' => {
                token.class = rtfGroup;
                token.major = if c == b'{' {
                    rtfBeginGroup
                } else {
                    rtfEndGroup
                };
            }
            b'\t' => {
                token.class = rtfControl;
                token.major = rtfSpecialChar;
                token.minor = rtfTab;
            }
            b'\\' => {
                let Some(c) = self.get_char(&mut token.spelling) else {
                    return token;
                };
                if c.is_ascii_alphabetic() {
                    let mut next = self.get_char(&mut token.spelling);
                    while next.is_some_and(|c| c.is_ascii_alphabetic()) {
                        next = self.get_char(&mut token.spelling);
                    }
                    let end = token.spelling.len() - usize::from(next.is_some());
                    Self::classify(&mut token, end);
                    let negative = next == Some(b'-');
                    if negative {
                        next = self.get_char(&mut token.spelling);
                    }
                    if next.is_some_and(|c| c.is_ascii_digit()) {
                        token.parameter = 0;
                        while let Some(c) = next.filter(u8::is_ascii_digit) {
                            token.parameter = token
                                .parameter
                                .wrapping_mul(10)
                                .wrapping_add(i32::from(c - b'0'));
                            next = self.get_char(&mut token.spelling);
                        }
                        if negative {
                            token.parameter = token.parameter.wrapping_neg();
                        }
                    }
                    if let Some(c) = next {
                        if c != b' ' {
                            self.pushed_char = Some(c);
                        }
                        token.spelling.pop();
                    }
                } else if c == b'\'' {
                    let first = self.get_char(&mut token.spelling);
                    let second = first.and_then(|_| self.get_char(&mut token.spelling));
                    match (first, second) {
                        (Some(a), Some(b)) if a.is_ascii_hexdigit() && b.is_ascii_hexdigit() => {
                            token.class = rtfText;
                            token.major = rtf_char_to_hex(a) * 16 + rtf_char_to_hex(b);
                        }
                        _ => {
                            token.class = rtfEOF;
                            self.error = -14;
                        }
                    }
                } else if matches!(c, b':' | b'{' | b'}' | b'\\') {
                    token.class = rtfText;
                    token.major = i32::from(c);
                } else {
                    let end = token.spelling.len();
                    Self::classify(&mut token, end);
                }
            }
            _ => {
                token.class = rtfText;
                token.major = i32::from(c);
            }
        }
        token
    }
}

/// Deterministic cases of `RTFCharSetToCodePage`. Unknown charsets return CP_ACP (0);
/// the platform-dependent `TranslateCharsetInfo` fallback is not called.
pub const fn charset_to_codepage(charset: i32) -> u32 {
    match charset {
        0 => 1252,
        2 => 42,
        77 => 2,
        128 => 932,
        129 => 949,
        130 => 1361,
        134 => 936,
        136 => 950,
        161 => 1253,
        162 => 1254,
        163 => 1258,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        255 => 1,
        _ => 0,
    }
}
