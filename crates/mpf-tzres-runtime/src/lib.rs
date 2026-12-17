//! Native packaging contract for Wine 11.22's data-only `tzres.dll`, commit
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask tzres-dll` builds `target/tzres-runtime/tzres.dll` (x64);
//! `--target i686-pc-windows-gnu` builds the `i686/` lane. Wine links
//! `tzres.rc` with `-Wb,--data-only`, so the DLL has no code, entry point,
//! export or import: its whole behavior is its string tables, which
//! `kernelbase` reads for time-zone display names (`@tzres.dll,-N`).
//!
//! This crate turns the source-owned inputs into those resources, mirroring
//! `tools/wrc`:
//! - `tzres.rc` is the pinned Wine source, byte for byte: one
//!   `LANG_ENGLISH, SUBLANG_DEFAULT` STRINGTABLE with literal numeric IDs.
//! - `translations.tsv` holds every non-fuzzy, non-obsolete, non-empty
//!   `msgstr` in Wine's `po/*.po` whose (context, msgid) is an rc string.
//! - As in `po.c` `translate_resources`, every 16-string block is duplicated
//!   per po language (sorted `po/*.po` order) and kept only if at least one of
//!   its strings is translated. Untranslated strings keep the English text with
//!   any `#msgctxt#...#` prefix removed.
//! - `en_US.po` maps to `0x0409`; `po.c` gives that translation version 1 so
//!   `winebuild` drops the original (version 0) block with the same key.
//! - Blocks follow `genres.c` `stringtable2res`.
//!
//! The live Wine oracle derives the same leaves independently from the pinned
//! `target/wine` sources and compares them with the builtin and the candidate.

use std::collections::BTreeMap;

pub const MODULE: &str = "tzres.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const RC_SOURCE: &str = include_str!("../tzres.rc");
pub const TRANSLATIONS: &str = include_str!("../translations.tsv");
pub const RT_STRING: u16 = 6;
pub const LANG_ENGLISH_US: u16 = 0x0409;
const CONTEXT_MAGIC: &str = "#msgctxt#";

type Result<T> = std::result::Result<T, String>;

/// One `RT_STRING` block: name (`id / 16 + 1`), language, data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub name: u16,
    pub language: u16,
    pub data: Vec<u8>,
}

/// (msgctxt, msgid) -> msgstr for one po language.
pub type Catalog = BTreeMap<(Option<String>, String), String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub po: String,
    pub language: u16,
    pub texts: Catalog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Word(String),
    Str(String),
    Comma,
    Open,
    Close,
}

fn strip_comments(source: &str) -> Result<String> {
    let mut out = String::new();
    let mut rest = source;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let end = rest[at + 2..].find("*/").ok_or("unterminated comment")?;
        out.push(' ');
        rest = &rest[at + 2 + end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn tokens(source: &str) -> Result<Vec<Tok>> {
    let mut out = Vec::new();
    for line in strip_comments(source)?.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            if !(trimmed == "#include \"winresrc.h\"" || trimmed == "#pragma makedep po") {
                return Err(format!("unsupported preprocessor line {trimmed:?}"));
            }
            continue;
        }
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                c if c.is_whitespace() => {}
                ',' => out.push(Tok::Comma),
                '{' => out.push(Tok::Open),
                '}' => out.push(Tok::Close),
                '"' => {
                    let mut s = String::new();
                    loop {
                        match chars.next().ok_or("unterminated string")? {
                            '"' if chars.peek() == Some(&'"') => {
                                chars.next();
                                s.push('"');
                            }
                            '"' => break,
                            '\\' => return Err("unsupported escape in rc string".into()),
                            c => s.push(c),
                        }
                    }
                    out.push(Tok::Str(s));
                }
                c if c.is_ascii_alphanumeric() || c == '_' => {
                    let mut w = String::from(c);
                    while let Some(&n) = chars.peek() {
                        if !(n.is_ascii_alphanumeric() || n == '_') {
                            break;
                        }
                        w.push(n);
                        chars.next();
                    }
                    out.push(Tok::Word(w));
                }
                c => return Err(format!("unexpected rc character {c:?}")),
            }
        }
    }
    Ok(out)
}

/// Parses the subset of the rc grammar that `tzres.rc` uses: one English
/// LANGUAGE statement, then STRINGTABLEs of `<decimal id> "<text>"`.
pub fn parse_source(source: &str) -> Result<BTreeMap<u16, String>> {
    let toks = tokens(source)?;
    let mut at = 0;
    let next = |at: &mut usize| -> Result<Tok> {
        let t = toks.get(*at).cloned().ok_or("unexpected end of rc")?;
        *at += 1;
        Ok(t)
    };
    let english = [
        Tok::Word("LANGUAGE".into()),
        Tok::Word("LANG_ENGLISH".into()),
        Tok::Comma,
        Tok::Word("SUBLANG_DEFAULT".into()),
    ];
    if toks.get(..4) != Some(&english[..]) {
        return Err("rc must start with LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT".into());
    }
    at += 4;
    let mut strings = BTreeMap::new();
    while at < toks.len() {
        if next(&mut at)? != Tok::Word("STRINGTABLE".into()) || next(&mut at)? != Tok::Open {
            return Err("only STRINGTABLE resources are supported".into());
        }
        loop {
            let id = match next(&mut at)? {
                Tok::Close => break,
                Tok::Word(w) if w.bytes().all(|b| b.is_ascii_digit()) => w
                    .parse::<u16>()
                    .map_err(|_| format!("string id {w} does not fit a WORD"))?,
                t => return Err(format!("expected string id, got {t:?}")),
            };
            if toks.get(at) == Some(&Tok::Comma) {
                at += 1;
            }
            let Tok::Str(text) = next(&mut at)? else {
                return Err(format!("string {id} has no text"));
            };
            if strings.insert(id, text).is_some() {
                return Err(format!("duplicate string {id}"));
            }
        }
    }
    if strings.is_empty() {
        return Err("no strings".into());
    }
    Ok(strings)
}

pub fn source() -> Result<BTreeMap<u16, String>> {
    parse_source(RC_SOURCE)
}

fn unescape(s: &str) -> Result<String> {
    let mut out = String::new();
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

/// Rows: po, LANGID (hex), msgctxt (empty for none), msgid, msgstr.
pub fn parse_translations(source: &str) -> Result<Vec<Translation>> {
    let mut out: Vec<Translation> = Vec::new();
    for line in source.lines().filter(|l| !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [po, language, context, msgid, msgstr] = cols[..] else {
            return Err(format!("bad translation row {line:?}"));
        };
        let language = u16::from_str_radix(language, 16).map_err(|e| e.to_string())?;
        if msgid.is_empty() || msgstr.is_empty() {
            return Err(format!("empty msgid or msgstr in {line:?}"));
        }
        if out.last().is_none_or(|t| t.po != po) {
            if out.iter().any(|t| t.po == po || t.language == language) {
                return Err(format!("language {po} is not contiguous or unique"));
            }
            if out.last().is_some_and(|t| t.po.as_str() >= po) {
                return Err(format!("po {po} is out of sorted order"));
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
        let context = (!context.is_empty()).then(|| context.to_owned());
        if current
            .texts
            .insert((context, unescape(msgid)?), unescape(msgstr)?)
            .is_some()
        {
            return Err(format!("duplicate translation in {po}: {line:?}"));
        }
    }
    Ok(out)
}

/// `get_message_context`: `#msgctxt#CTX#ID` -> (Some(CTX), ID).
pub fn split_context(raw: &str) -> (Option<&str>, &str) {
    raw.strip_prefix(CONTEXT_MAGIC)
        .and_then(|rest| rest.split_once('#'))
        .map_or((None, raw), |(c, id)| (Some(c), id))
}

/// `translate_string`; `None` keeps the raw English text (original resource).
fn translate(raw: &str, catalog: Option<&Catalog>, found: &mut usize) -> Result<String> {
    let Some(catalog) = catalog else {
        return Ok(raw.to_owned());
    };
    if raw.is_empty() {
        return Ok(String::new());
    }
    if !raw.chars().all(|c| (' '..='\x7f').contains(&c)) {
        return Err(format!("non-ASCII msgid {raw:?} is not supported"));
    }
    let (context, id) = split_context(raw);
    match catalog.get(&(context.map(str::to_owned), id.to_owned())) {
        Some(t) => {
            *found += 1;
            Ok(t.clone())
        }
        None => Ok(id.to_owned()),
    }
}

/// `build_stt_resources` + `stringtable2res`: (block name, data, found).
pub fn string_blocks(
    strings: &BTreeMap<u16, String>,
    catalog: Option<&Catalog>,
) -> Result<Vec<(u16, Vec<u8>, usize)>> {
    let mut blocks: BTreeMap<u16, [Option<&String>; 16]> = BTreeMap::new();
    for (id, text) in strings {
        blocks.entry(id >> 4).or_insert([None; 16])[usize::from(id & 15)] = Some(text);
    }
    blocks
        .into_iter()
        .map(|(block, entries)| {
            let mut data = Vec::new();
            let mut found = 0;
            for entry in entries {
                let text = match entry {
                    Some(t) => translate(t, catalog, &mut found)?,
                    None => String::new(),
                };
                let units: Vec<u16> = text.encode_utf16().collect();
                data.extend_from_slice(&(units.len() as u16).to_le_bytes());
                data.extend(units.iter().flat_map(|u| u.to_le_bytes()));
            }
            Ok((block + 1, data, found))
        })
        .collect()
}

/// Every block with its `.res` version: translations (sorted po order,
/// version 1 for 0x0409, else `u32::MAX`), then originals not replaced
/// (version 0).
pub fn versioned_resources() -> Result<Vec<(Resource, u32)>> {
    let strings = source()?;
    let mut out = Vec::new();
    for t in parse_translations(TRANSLATIONS)? {
        let version = if t.language == LANG_ENGLISH_US {
            1
        } else {
            u32::MAX
        };
        for (name, data, found) in string_blocks(&strings, Some(&t.texts))? {
            if found > 0 {
                let r = Resource {
                    name,
                    language: t.language,
                    data,
                };
                out.push((r, version));
            }
        }
    }
    for (name, data, _) in string_blocks(&strings, None)? {
        let replaced = out
            .iter()
            .any(|(t, _)| (t.name, t.language) == (name, LANG_ENGLISH_US));
        if !replaced {
            let r = Resource {
                name,
                language: LANG_ENGLISH_US,
                data,
            };
            out.push((r, 0));
        }
    }
    Ok(out)
}

/// The blocks in PE directory order (name, language).
pub fn resources() -> Result<Vec<Resource>> {
    let mut out: Vec<Resource> = versioned_resources()?.into_iter().map(|r| r.0).collect();
    out.sort_by_key(|r| (r.name, r.language));
    Ok(out)
}

/// A Win32 `.res` file: the null header, then every block.
pub fn res_file() -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let entry = |out: &mut Vec<u8>, kind: u16, name: u16, lang: u16, version: u32, data: &[u8]| {
        let mut header = Vec::new();
        for v in [0xffff, kind, 0xffff, name] {
            header.extend_from_slice(&u16::to_le_bytes(v));
        }
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(&(if kind == 0 { 0u16 } else { 0x1030 }).to_le_bytes());
        header.extend_from_slice(&lang.to_le_bytes());
        header.extend_from_slice(&version.to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(header.len() as u32 + 8).to_le_bytes());
        out.extend_from_slice(&header);
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    };
    entry(&mut out, 0, 0, 0, 0, &[]);
    for (r, version) in versioned_resources()? {
        entry(&mut out, RT_STRING, r.name, r.language, version, &r.data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_has_426_strings_with_contexts() {
        let s = source().unwrap();
        assert_eq!(s.len(), 426);
        assert_eq!(
            s[&39616],
            "#msgctxt#maximum 31 characters#Afghanistan Standard Time"
        );
        assert_eq!(s[&39618], "(UTC+04:30) Kabul");
    }

    #[test]
    fn string_blocks_hold_sixteen_counted_strings_and_strip_contexts() {
        let mut strings = BTreeMap::new();
        strings.insert(17u16, "#msgctxt#c#ab".to_owned());
        strings.insert(31u16, "z".to_owned());
        let mut catalog = Catalog::new();
        catalog.insert((Some("c".into()), "ab".into()), "XY".into());
        let raw = string_blocks(&strings, None).unwrap();
        assert_eq!(raw[0].0, 2);
        assert_eq!(raw[0].1.len(), 32 + 2 * 13 + 2);
        let empty = Catalog::new();
        let stripped = string_blocks(&strings, Some(&empty)).unwrap();
        assert_eq!((stripped[0].1.len(), stripped[0].2), (32 + 4 + 2, 0));
        let translated = string_blocks(&strings, Some(&catalog)).unwrap();
        assert_eq!(translated[0].2, 1);
        assert_eq!(&translated[0].1[2..8], &[2, 0, b'X', 0, b'Y', 0]);
    }

    #[test]
    fn resources_cover_2795_leaves_and_drop_replaced_originals() {
        let all = resources().unwrap();
        assert_eq!(all.len(), 2795);
        let versioned = versioned_resources().unwrap();
        assert!(versioned.iter().all(|(_, v)| *v != 0));
        let mut languages: Vec<u16> = all.iter().map(|r| r.language).collect();
        languages.sort();
        languages.dedup();
        assert_eq!(languages.len(), 21);
        assert!(all.iter().all(|r| !String::from_utf16_lossy(
            &r.data
                .chunks(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>()
        )
        .contains("#msgctxt#")));
    }

    #[test]
    fn res_file_entries_are_aligned_and_complete() {
        let res = res_file().unwrap();
        let (mut at, mut count) = (0, 0);
        while at < res.len() {
            let size = u32::from_le_bytes(res[at..at + 4].try_into().unwrap()) as usize;
            let header = u32::from_le_bytes(res[at + 4..at + 8].try_into().unwrap()) as usize;
            assert_eq!(header, 32);
            at += (header + size).next_multiple_of(4);
            count += 1;
        }
        assert_eq!((at, count), (res.len(), 2796));
    }

    #[test]
    fn parsers_fail_closed() {
        for bad in [
            "x\t0409\t\tmsg\n",
            "a\t0001\t\tm\t\n",
            "b\t0001\t\tm\tx\na\t0002\t\tm\tx\n",
            "a\t0001\t\tm\tx\nb\t0001\t\tm\tx\n",
            "a\t0001\t\tm\tx\na\t0001\t\tm\ty\n",
            "a\t0001\t\tm\\q\tx\n",
        ] {
            assert!(parse_translations(bad).is_err(), "{bad:?}");
        }
        for bad in [
            "STRINGTABLE { 1 \"x\" }",
            "LANGUAGE LANG_GERMAN, SUBLANG_DEFAULT\nSTRINGTABLE { 1 \"x\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { 1 \"a\\n\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { A \"x\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { 70000 \"x\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { 1 \"x\" 1 \"y\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\n1 MENU { }",
            "#define X 1\nLANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { 1 \"x\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT /* open",
        ] {
            assert!(parse_source(bad).is_err(), "{bad:?}");
        }
        assert_eq!(split_context("#msgctxt#c#id"), (Some("c"), "id"));
        assert_eq!(split_context("#msgctxt#c"), (None, "#msgctxt#c"));
    }
}
