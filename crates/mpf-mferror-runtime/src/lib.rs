//! Native packaging contract for Wine 11.22's no-entry `mferror.dll`, commit
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask mferror-dll` builds `target/mferror-runtime/mferror.dll` (x64);
//! `--target i686-pc-windows-gnu` builds the `i686/` lane. The DLL has no code,
//! entry point, export or imported DLL: Wine's Makefile links `mferror.mc` with
//! `-Wl,-noentry`, so its whole behavior is the `RT_MESSAGETABLE` resource.
//!
//! This crate turns the source-owned inputs into that resource, mirroring
//! `tools/wmc`:
//! - `mferror.mc` is the pinned Wine source, byte for byte. Every message text
//!   is the concatenation of its lines, each terminated by `\n` (`mcl.c`).
//! - `translations.tsv` holds every non-fuzzy, non-obsolete, context-free and
//!   non-empty `msgstr` in Wine's `po/*.po` whose `msgid` is a message text.
//!   As in `po.c` `translate_messages`, a language is emitted only if at least
//!   one message is translated; untranslated messages keep the English text.
//!   Languages follow `LINGUAS` order (sorted po names), then the original ENU
//!   table (`add_translations` prepends translations).
//! - `en_US.po` maps to `0x0409`, the same language as the original table.
//!   `po.c` gives that "translation" resource version 1 so it takes precedence
//!   over the original (version 0); the duplicate original is therefore dropped.
//! - Each table follows `write.c` `output_bin_data`: block count, sorted
//!   consecutive-ID blocks `{lo, hi, offset}`, then Unicode entries
//!   `{u16 length, u16 flags=1, UTF-16LE text + NUL, padded to 4}`.
//!
//! The live Wine oracle derives the same tables independently from the pinned
//! `target/wine` sources and compares them with the builtin and the candidate.

use std::collections::BTreeMap;

pub const MODULE: &str = "mferror.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const MESSAGE_SOURCE: &str = include_str!("../mferror.mc");
pub const TRANSLATIONS: &str = include_str!("../translations.tsv");
pub const RT_MESSAGETABLE: u16 = 11;
pub const RESOURCE_ID: u16 = 1;
pub const LANG_ENGLISH_US: u16 = 0x0409;
const SEVERITY_ERROR: u32 = 3;
const SEVERITY_SUCCESS: u32 = 0;
const FACILITY_MF: u32 = 0xd;

type Result<T> = std::result::Result<T, String>;

/// One message: the 32-bit ID wmc writes (`complete_msg`) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: u32,
    pub symbol: String,
    pub text: String,
}

/// A translated language from `translations.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub po: String,
    pub language: u16,
    pub texts: BTreeMap<u32, String>,
}

/// Parses the subset of the message-compiler grammar that `mferror.mc` uses.
pub fn parse_messages(source: &str) -> Result<Vec<Message>> {
    let mut messages = Vec::new();
    let mut lines = source.lines();
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    while let Some(line) = lines.next() {
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("unexpected mc line {line:?}"))?;
        match key {
            "LanguageNames" | "SeverityNames" | "FacilityNames" => {
                let mut block = value.to_owned();
                while !block.ends_with(')') {
                    block.push('\n');
                    block.push_str(lines.next().ok_or("unterminated name table")?);
                }
                let expected = match key {
                    "LanguageNames" => "(ENU=0x409:mferror)",
                    "SeverityNames" => {
                        "(Error=0x3:STATUS_SEVERITY_ERROR\nSuccess=0x0:STATUS_SEVERITY_SUCCESS)"
                    }
                    _ => "(MF=0xd:FACILITY_MF)",
                };
                if block != expected {
                    return Err(format!("unexpected {key} {block:?}"));
                }
            }
            "MessageId" | "Severity" | "Facility" | "SymbolicName" => {
                if fields.insert(key, value).is_some() {
                    return Err(format!("duplicate {key}"));
                }
            }
            "Language" => {
                if value != "ENU" {
                    return Err(format!("unexpected language {value:?}"));
                }
                let mut text = String::new();
                loop {
                    let line = lines.next().ok_or("unterminated message text")?;
                    if line == "." {
                        break;
                    }
                    text.push_str(line);
                    text.push('\n');
                }
                let number: u32 = fields
                    .get("MessageId")
                    .ok_or("missing MessageId")?
                    .parse()
                    .map_err(|e| format!("MessageId: {e}"))?;
                let severity = match fields.get("Severity").copied() {
                    Some("Error") => SEVERITY_ERROR,
                    Some("Success") => SEVERITY_SUCCESS,
                    other => return Err(format!("severity {other:?}")),
                };
                if fields.get("Facility").copied() != Some("MF") || number > 0xffff {
                    return Err(format!("unexpected facility or id near {number}"));
                }
                let symbol = fields.get("SymbolicName").ok_or("missing SymbolicName")?;
                messages.push(Message {
                    id: (severity << 30) | (FACILITY_MF << 16) | number,
                    symbol: (*symbol).to_owned(),
                    text,
                });
                fields.clear();
            }
            _ => return Err(format!("unexpected mc key {key:?}")),
        }
    }
    if !fields.is_empty() {
        return Err("trailing message header without text".into());
    }
    Ok(messages)
}

fn unescape(s: &str) -> Result<String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next() {
            Some('n') => '\n',
            Some('t') => '\t',
            Some('\\') => '\\',
            other => return Err(format!("bad escape {other:?}")),
        });
    }
    Ok(out)
}

/// Parses `translations.tsv`; languages must be contiguous and unique.
pub fn parse_translations(source: &str, messages: &[Message]) -> Result<Vec<Translation>> {
    let mut out: Vec<Translation> = Vec::new();
    for line in source.lines().filter(|l| !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [po, language, id, text] = cols[..] else {
            return Err(format!("bad translation row {line:?}"));
        };
        let language = u16::from_str_radix(language, 16).map_err(|e| e.to_string())?;
        let id = u32::from_str_radix(id, 16).map_err(|e| e.to_string())?;
        if !messages.iter().any(|m| m.id == id) {
            return Err(format!("translation for unknown message {id:08x}"));
        }
        if out.last().is_none_or(|t| t.po != po) {
            if out.iter().any(|t| t.po == po || t.language == language) {
                return Err(format!("language {po} is not contiguous or unique"));
            }
            if out.last().is_some_and(|t| t.po.as_str() >= po) {
                return Err(format!("po {po} is out of LINGUAS order"));
            }
            out.push(Translation {
                po: po.to_owned(),
                language,
                texts: BTreeMap::new(),
            });
        }
        let current = out.last_mut().ok_or("no language")?;
        if current.language != language {
            return Err(format!("po {po} changes language"));
        }
        if current.texts.insert(id, unescape(text)?).is_some() {
            return Err(format!("duplicate translation {po} {id:08x}"));
        }
    }
    Ok(out)
}

/// `write.c` `output_bin_data` for one language.
pub fn message_table(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.0);
    let mut blocks: Vec<(u32, u32, Vec<&str>)> = Vec::new();
    for (id, text) in sorted {
        match blocks.last_mut() {
            Some(block) if block.1.checked_add(1) == Some(id) => {
                block.1 = id;
                block.2.push(text);
            }
            _ => blocks.push((id, id, vec![text])),
        }
    }
    let mut head = Vec::new();
    let mut body = Vec::new();
    let base = 4 * (blocks.len() * 3 + 1);
    head.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
    for (lo, hi, texts) in &blocks {
        head.extend_from_slice(&lo.to_le_bytes());
        head.extend_from_slice(&hi.to_le_bytes());
        head.extend_from_slice(&((base + body.len()) as u32).to_le_bytes());
        for text in texts {
            let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let len = (2 * units.len() + 3) & !3;
            body.extend_from_slice(&((len + 4) as u16).to_le_bytes());
            body.extend_from_slice(&1u16.to_le_bytes());
            let start = body.len();
            body.extend(units.iter().flat_map(|u| u.to_le_bytes()));
            body.resize(start + len, 0);
        }
    }
    head.extend_from_slice(&body);
    head
}

/// Every emitted language and its table, in wmc's `.res` order.
pub fn resources() -> Result<Vec<(u16, Vec<u8>)>> {
    let messages = parse_messages(MESSAGE_SOURCE)?;
    let translations = parse_translations(TRANSLATIONS, &messages)?;
    let mut out = Vec::new();
    for t in &translations {
        let entries: Vec<(u32, &str)> = messages
            .iter()
            .map(|m| (m.id, t.texts.get(&m.id).unwrap_or(&m.text).as_str()))
            .collect();
        out.push((t.language, message_table(&entries)));
    }
    if !translations.iter().any(|t| t.language == LANG_ENGLISH_US) {
        let entries: Vec<(u32, &str)> = messages.iter().map(|m| (m.id, m.text.as_str())).collect();
        out.push((LANG_ENGLISH_US, message_table(&entries)));
    }
    Ok(out)
}

/// A Win32 `.res` file as `write.c` `write_res_file` emits it, after the
/// duplicate-language resolution described in the module documentation.
pub fn res_file() -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let put16 = |o: &mut Vec<u8>, v: u16| o.extend_from_slice(&v.to_le_bytes());
    let put32 = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
    put32(&mut out, 0);
    put32(&mut out, 32);
    for v in [0xffff, 0, 0xffff, 0] {
        put16(&mut out, v);
    }
    put32(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put32(&mut out, 0);
    put32(&mut out, 0);
    for (language, data) in resources()? {
        put32(&mut out, data.len() as u32);
        put32(&mut out, 32);
        for v in [0xffff, RT_MESSAGETABLE, 0xffff, RESOURCE_ID] {
            put16(&mut out, v);
        }
        put32(&mut out, 0);
        put16(&mut out, 0x30);
        put16(&mut out, language);
        put32(
            &mut out,
            if language == LANG_ENGLISH_US {
                1
            } else {
                u32::MAX
            },
        );
        put32(&mut out, 0);
        out.extend_from_slice(&data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_has_101_messages_with_wmc_ids_and_lf_texts() {
        let m = parse_messages(MESSAGE_SOURCE).unwrap();
        assert_eq!(m.len(), 101);
        assert_eq!(m[0].id, 0xc00d_36b0);
        assert_eq!(m[0].symbol, "MF_E_PLATFORM_NOT_INITIALIZED");
        assert_eq!(m[0].text, "Media Foundation platform is not initialized.\n");
        assert_eq!(m.iter().filter(|m| m.id >> 30 == 0).count(), 3);
        assert!(m
            .iter()
            .all(|m| m.text.ends_with('\n') && !m.text.contains('\r')));
        assert!(!MESSAGE_SOURCE.contains('\r'));
    }

    #[test]
    fn languages_follow_linguas_and_drop_the_duplicate_original() {
        let r = resources().unwrap();
        let langs: Vec<u16> = r.iter().map(|x| x.0).collect();
        assert_eq!(
            langs,
            [
                0x0001, 0x8026, 0x0003, 0x0005, 0x0006, 0x0007, 0x0009, 0x0409, 0x000a, 0x000b,
                0x000c, 0x001a, 0x000e, 0x0010, 0x0011, 0x0037, 0x0012, 0x0027, 0x0414, 0x0013,
                0x0015, 0x0416, 0x0816, 0x0018, 0x0019, 0x005b, 0x001b, 0x0024, 0x001d, 0x001f,
                0x0022, 0x0804, 0x0404
            ]
        );
        let messages = parse_messages(MESSAGE_SOURCE).unwrap();
        let english: Vec<(u32, &str)> = messages.iter().map(|m| (m.id, m.text.as_str())).collect();
        let original = message_table(&english);
        assert_eq!(
            r[7].1, original,
            "en_US translation equals the original table"
        );
        assert_eq!(u32::from_le_bytes(original[..4].try_into().unwrap()), 28);
        let total: usize = r.iter().map(|x| x.1.len()).sum();
        assert!(total > 100_000);
    }

    #[test]
    fn table_layout_matches_output_bin_data() {
        let t = message_table(&[(5, "ab\n"), (3, "x"), (4, "")]);
        // One block 3..5: header 16 bytes, entries 4+4, 4+4, 4+8.
        assert_eq!(
            t,
            [
                1, 0, 0, 0, 3, 0, 0, 0, 5, 0, 0, 0, 16, 0, 0, 0, //
                8, 0, 1, 0, b'x', 0, 0, 0, //
                8, 0, 1, 0, 0, 0, 0, 0, //
                12, 0, 1, 0, b'a', 0, b'b', 0, b'\n', 0, 0, 0
            ]
        );
        let split = message_table(&[(1, "a"), (3, "b"), (u32::MAX, "c")]);
        assert_eq!(u32::from_le_bytes(split[..4].try_into().unwrap()), 3);
    }

    #[test]
    fn translation_rows_fail_closed() {
        let m = parse_messages(MESSAGE_SOURCE).unwrap();
        let ok = "de\t0007\tc00d36b0\tA\\nB\\t\\\\\n";
        let t = parse_translations(ok, &m).unwrap();
        assert_eq!(t[0].texts[&0xc00d_36b0], "A\nB\t\\");
        for bad in [
            "de\t0007\tc00d36b0\n",
            "de\t0007\t00000001\tx\n",
            "de\t0007\tc00d36b0\tx\\q\n",
            "de\t0007\tc00d36b0\tx\nde\t0007\tc00d36b0\ty\n",
            "de\t0007\tc00d36b0\tx\nar\t0001\tc00d36b0\tx\n",
            "de\t0007\tc00d36b0\tx\nfr\t0007\tc00d36b0\tx\n",
        ] {
            assert!(parse_translations(bad, &m).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn res_file_has_null_header_and_one_entry_per_language() {
        let res = res_file().unwrap();
        assert_eq!(&res[..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        let mut at = 32;
        let mut count = 0;
        while at < res.len() {
            let size = u32::from_le_bytes(res[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!(
                &res[at + 8..at + 16],
                &[0xff, 0xff, 11, 0, 0xff, 0xff, 1, 0]
            );
            assert_eq!(size % 4, 0);
            at += 32 + size;
            count += 1;
        }
        assert_eq!((at, count), (res.len(), 33));
    }

    #[test]
    fn mc_parser_rejects_unknown_shapes() {
        for bad in [
            "MessageId=1\nSeverity=Error\nFacility=MF\nSymbolicName=X\nLanguage=DEU\nx\n.\n",
            "MessageId=1\nSeverity=Warning\nFacility=MF\nSymbolicName=X\nLanguage=ENU\nx\n.\n",
            "MessageId=1\nSeverity=Error\nFacility=MF\nSymbolicName=X\nLanguage=ENU\nx\n",
            "MessageId=1\nMessageId=2\n",
            "Bogus=1\n",
            "MessageId=1\n",
        ] {
            assert!(parse_messages(bad).is_err(), "{bad:?}");
        }
    }
}
