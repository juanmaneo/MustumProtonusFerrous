//! Port of the pure schema-definition parsing helpers in Wine's `schema.c`.
//!
//! The LDAP query in `load_schema` remains outside this module; this module handles the
//! server-provided `attributeTypes` strings once received.

/// One parsed LDAP attribute type definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaDefinition {
    /// The definition's object identifier.
    pub oid: Vec<u16>,
    /// Attribute names, in the order supplied by the schema.
    pub names: Vec<Vec<u16>>,
    /// Optional syntax OID.
    pub syntax: Option<Vec<u16>>,
    /// Whether `SINGLE-VALUE` was present.
    pub single_value: bool,
}

/// Parses one RFC 4512-style attribute type definition using Wine's supported token subset.
///
/// As in Wine's parser, `DESC`, `EQUALITY`, `ORDERING`, `SUBSTR`, `SUP`, `USAGE`, and
/// `X-ORDERED` are ignored along with their following value. Unknown tokens and malformed
/// required values are rejected.
pub fn parse_schema_definition(input: &[u16]) -> Option<SchemaDefinition> {
    let input = crate::cstr(input);
    let mut parser = Parser { input, pos: 0 };
    parser.skip_space();
    if !parser.consume(b'(' as u16) {
        return None;
    }

    let oid = parser.parse_oid()?;
    let mut names = Vec::new();
    let mut syntax = None;
    let mut single_value = false;

    loop {
        parser.skip_space();
        match parser.peek() {
            Some(c) if c == b')' as u16 => {
                return Some(SchemaDefinition {
                    oid,
                    names,
                    syntax,
                    single_value,
                });
            }
            None => return None,
            _ if parser.consume_prefix("NAME") => names = parser.parse_names()?,
            _ if parser.consume_prefix("SYNTAX") => syntax = Some(parser.parse_oid()?),
            _ if parser.consume_prefix("SINGLE-VALUE") => single_value = true,
            _ if parser.consume_prefix("NO-USER-MODIFICATION") => {}
            _ if parser.skip_unsupported() => {}
            _ => return None,
        }
    }
}

struct Parser<'a> {
    input: &'a [u16],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u16> {
        self.input.get(self.pos).copied()
    }

    fn consume(&mut self, expected: u16) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(is_space) {
            self.pos += 1;
        }
    }

    fn consume_prefix(&mut self, prefix: &str) -> bool {
        let units = prefix.encode_utf16().collect::<Vec<_>>();
        if self
            .input
            .get(self.pos..self.pos.saturating_add(units.len()))
            .is_some_and(|candidate| ascii_eq_fold(candidate, &units))
        {
            self.pos += units.len();
            true
        } else {
            false
        }
    }

    fn parse_oid(&mut self) -> Option<Vec<u16>> {
        self.skip_space();
        let (start, end, next) = if self.consume(b'\'' as u16) {
            let start = self.pos;
            let end = self.find(b'\'' as u16)?;
            (start, end, end + 1)
        } else {
            let start = self.pos;
            while self.peek().is_some_and(|c| !is_space(c)) {
                self.pos += 1;
            }
            let end = self.pos;
            let next = if self.peek().is_some() {
                self.pos + 1
            } else {
                self.pos
            };
            (start, end, next)
        };
        // `start..end` is in bounds by construction: `end` comes from `find` (which
        // searches from `self.pos`) or is `self.pos` itself, and `start <= end`.
        self.pos = next;
        Some(self.input[start..end].to_vec())
    }

    fn parse_names(&mut self) -> Option<Vec<Vec<u16>>> {
        self.skip_space();
        if self.consume(b'\'' as u16) {
            let start = self.pos;
            let end = self.find(b'\'' as u16)?;
            let name = self.input[start..end].to_vec();
            self.pos = end + 1;
            return Some(vec![name]);
        }
        if !self.consume(b'(' as u16) {
            return None;
        }

        let mut names = Vec::new();
        loop {
            self.skip_space();
            if self.consume(b')' as u16) {
                return Some(names);
            }
            if !self.consume(b'\'' as u16) {
                return None;
            }
            let start = self.pos;
            let end = self.find(b'\'' as u16)?;
            names.push(self.input[start..end].to_vec());
            self.pos = end + 1;
        }
    }

    fn skip_unsupported(&mut self) -> bool {
        const TOKENS: [&str; 7] = [
            "DESC",
            "EQUALITY",
            "ORDERING",
            "SUBSTR",
            "SUP",
            "USAGE",
            "X-ORDERED",
        ];
        let Some(token) = TOKENS.iter().find(|&&token| self.starts_with(token)) else {
            return false;
        };
        self.pos += token.len();
        self.skip_token();
        true
    }

    fn starts_with(&self, text: &str) -> bool {
        let units = text.encode_utf16().collect::<Vec<_>>();
        self.input
            .get(self.pos..self.pos.saturating_add(units.len()))
            .is_some_and(|candidate| ascii_eq_fold(candidate, &units))
    }

    fn skip_token(&mut self) {
        self.skip_space();
        if self.consume(b'\'' as u16) {
            while let Some(c) = self.peek() {
                self.pos += 1;
                if c == b'\'' as u16 {
                    break;
                }
            }
        } else {
            while self.peek().is_some_and(|c| !is_space(c)) {
                self.pos += 1;
            }
        }
    }

    fn find(&self, needle: u16) -> Option<usize> {
        self.input[self.pos..]
            .iter()
            .position(|&c| c == needle)
            .map(|offset| self.pos + offset)
    }
}

fn is_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0a | 0x0d)
}

fn ascii_fold(unit: u16) -> u16 {
    if matches!(unit, 0x41..=0x5a) {
        unit + 0x20
    } else {
        unit
    }
}

/// Case-insensitive ASCII comparison of two equal-length wide strings.
fn ascii_eq_fold(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&left, &right)| ascii_fold(left) == ascii_fold(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &str) -> Option<SchemaDefinition> {
        parse_schema_definition(&input.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn parses_single_name_and_syntax() {
        assert_eq!(
            parse("( 2.5.4.3 NAME 'cn' SYNTAX '1.3.6.1.4.1.1466.115.121.1.15' )"),
            Some(SchemaDefinition {
                oid: "2.5.4.3".encode_utf16().collect(),
                names: vec!["cn".encode_utf16().collect()],
                syntax: Some("1.3.6.1.4.1.1466.115.121.1.15".encode_utf16().collect()),
                single_value: false,
            })
        );
    }

    #[test]
    fn parses_aliases_and_supported_flags() {
        let definition = parse(
            "( 2.5.4.11 NAME ( 'ou' 'organizationalUnitName' ) SINGLE-VALUE NO-USER-MODIFICATION )",
        )
        .unwrap();
        assert_eq!(definition.names.len(), 2);
        assert_eq!(definition.names[0], "ou".encode_utf16().collect::<Vec<_>>());
        assert_eq!(
            definition.names[1],
            "organizationalUnitName".encode_utf16().collect::<Vec<_>>()
        );
        assert!(definition.single_value);
        assert_eq!(definition.syntax, None);
    }

    #[test]
    fn skips_wine_ignored_attribute_tokens() {
        assert!(parse("( 1.2 NAME 'x' DESC 'description' EQUALITY caseExactMatch ORDERING x SUBSTR x SUP x USAGE userApplications X-ORDERED 'VALUES' )").is_some());
    }

    #[test]
    fn rejects_invalid_or_incomplete_definitions() {
        for input in [
            "",
            "1.2 NAME 'x'",
            "( 1.2 NAME x )",
            "( 1.2 SYNTAX )",
            "( 1.2 UNKNOWN x )",
            "( 1.2 NAME 'unterminated )",
            "( 1.2 NAME 'x'",
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
    }

    #[test]
    fn quoted_values_stop_at_embedded_nul_like_wine() {
        assert_eq!(parse("( 2.5.4.3 NAME 'x\u{0}y' )"), None);
    }

    #[test]
    fn rejects_unterminated_quoted_values() {
        for input in [
            "( '2.5.4.3",
            "( 2.5.4.3 SYNTAX '1.2.3",
            "( 2.5.4.3 NAME ( 'unterminated )",
            "( 2.5.4.3 NAME ( 'ou 'organizationalUnitName )",
            "( 1.2 NAME 'x' DESC 'oops",
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
    }

    #[test]
    fn rejects_unquoted_name_list_entries() {
        // Wine's parse_name only accepts quoted strings inside a NAME list.
        assert_eq!(parse("( 2.5.4.3 NAME ( ou ) )"), None);
    }
}
