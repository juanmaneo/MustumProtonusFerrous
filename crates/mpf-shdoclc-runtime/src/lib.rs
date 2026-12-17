//! Native packaging contract for Wine 11.22's data-only `shdoclc.dll`, commit
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask shdoclc-dll` builds `target/shdoclc-runtime/shdoclc.dll` (x64);
//! `--target i686-pc-windows-gnu` builds the `i686/` lane. Wine links
//! `shdoclc.rc` with `-Wb,--data-only`, so the DLL has no code, entry point,
//! export or import: its whole behavior is its resources.
//!
//! This crate turns the source-owned inputs into those resources, mirroring
//! `tools/wrc`:
//! - `shdoclc.rc`, `shdoclc.h`, `mshtmcid.h` and `ERROR.HTM` are the pinned
//!   Wine sources, byte for byte. The rc defines two string tables, one
//!   context menu and one HTML page, all `LANG_ENGLISH, SUBLANG_DEFAULT`.
//! - `translations.tsv` holds every non-fuzzy, non-obsolete, non-empty
//!   `msgstr` in Wine's `po/*.po` whose (context, msgid) is an rc string.
//! - As in `po.c` `translate_resources`, every English menu and every 16-string
//!   block is duplicated per po language (`LINGUAS` order) and kept only if at
//!   least one of its strings is translated. Untranslated strings keep the
//!   English text with any `#msgctxt#...#` prefix removed. HTML is never
//!   translated.
//! - `en_US.po` maps to `0x0409`; `po.c` gives that translation version 1 so
//!   `winebuild` drops the original (version 0) resource with the same key.
//! - Menus follow `genres.c` `menu2res` (normal `MENU`), string tables
//!   `stringtable2res`, HTML `html2res` (raw file bytes, upper-cased name).
//!
//! The live Wine oracle derives the same leaves independently from the pinned
//! `target/wine` sources and compares them with the builtin and the candidate.

use std::collections::BTreeMap;

pub const MODULE: &str = "shdoclc.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const RC_SOURCE: &str = include_str!("../shdoclc.rc");
pub const RC_HEADER: &str = include_str!("../shdoclc.h");
pub const MSHTMCID_HEADER: &str = include_str!("../mshtmcid.h");
pub const ERROR_HTM: &[u8] = include_bytes!("../ERROR.HTM");
pub const TRANSLATIONS: &str = include_str!("../translations.tsv");
pub const RT_MENU: u16 = 4;
pub const RT_STRING: u16 = 6;
pub const RT_HTML: u16 = 23;
pub const LANG_ENGLISH_US: u16 = 0x0409;
const MF_POPUP: u16 = 0x0010;
const MF_END: u16 = 0x0080;
const CONTEXT_MAGIC: &str = "#msgctxt#";

type Result<T> = std::result::Result<T, String>;

/// A resource type or name: PE directories list names before IDs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResName {
    Name(String),
    Id(u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: u16,
    pub name: ResName,
    pub language: u16,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Separator,
    Command { text: String, id: u16 },
    Popup { text: String, items: Vec<MenuItem> },
}

/// The parsed English rc contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub strings: BTreeMap<u16, String>,
    pub menu_id: u16,
    pub menu: Vec<MenuItem>,
    pub html_name: String,
}

/// (msgctxt, msgid) -> msgstr for one po language.
pub type Catalog = BTreeMap<(Option<String>, String), String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub po: String,
    pub language: u16,
    pub texts: Catalog,
}

/// `#define NAME <integer>` lines; other preprocessor lines are ignored.
pub fn defines(headers: &[&str]) -> Result<BTreeMap<String, i64>> {
    let mut out = BTreeMap::new();
    for line in headers.iter().flat_map(|h| h.lines()) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let ["#define", name, value] = parts[..] else {
            continue;
        };
        let Ok(value) = value.parse::<i64>() else {
            continue;
        };
        if out
            .insert(name.to_owned(), value)
            .is_some_and(|v| v != value)
        {
            return Err(format!("conflicting #define {name}"));
        }
    }
    Ok(out)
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
        if line.trim_start().starts_with('#') {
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
                c if c.is_ascii_alphanumeric() || c == '_' || c == '.' => {
                    let mut w = String::from(c);
                    while let Some(&n) = chars.peek() {
                        if !(n.is_ascii_alphanumeric() || n == '_' || n == '.') {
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

struct Parser<'a> {
    toks: Vec<Tok>,
    at: usize,
    defines: &'a BTreeMap<String, i64>,
}

impl Parser<'_> {
    fn next(&mut self) -> Result<Tok> {
        let t = self
            .toks
            .get(self.at)
            .cloned()
            .ok_or("unexpected end of rc")?;
        self.at += 1;
        Ok(t)
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn expect(&mut self, t: Tok) -> Result<()> {
        let got = self.next()?;
        if got == t {
            Ok(())
        } else {
            Err(format!("expected {t:?}, got {got:?}"))
        }
    }
    fn word(&mut self) -> Result<String> {
        match self.next()? {
            Tok::Word(w) => Ok(w),
            t => Err(format!("expected identifier, got {t:?}")),
        }
    }
    fn string(&mut self) -> Result<String> {
        match self.next()? {
            Tok::Str(s) => Ok(s),
            t => Err(format!("expected string, got {t:?}")),
        }
    }
    fn id(&mut self) -> Result<u16> {
        let w = self.word()?;
        let v = *self
            .defines
            .get(&w)
            .ok_or_else(|| format!("undefined identifier {w}"))?;
        u16::try_from(v).map_err(|_| format!("{w}={v} does not fit a WORD"))
    }
    fn skip_comma(&mut self) {
        if self.peek() == Some(&Tok::Comma) {
            self.at += 1;
        }
    }
    fn items(&mut self) -> Result<Vec<MenuItem>> {
        self.expect(Tok::Open)?;
        let mut items = Vec::new();
        loop {
            match self.next()? {
                Tok::Close => break,
                Tok::Word(w) if w == "MENUITEM" => {
                    if self.peek() == Some(&Tok::Word("SEPARATOR".into())) {
                        self.at += 1;
                        items.push(MenuItem::Separator);
                    } else {
                        let text = self.string()?;
                        self.skip_comma();
                        let id = self.id()?;
                        items.push(MenuItem::Command { text, id });
                    }
                }
                Tok::Word(w) if w == "POPUP" => {
                    let text = self.string()?;
                    let items_inner = self.items()?;
                    items.push(MenuItem::Popup {
                        text,
                        items: items_inner,
                    });
                }
                t => return Err(format!("unsupported menu token {t:?}")),
            }
        }
        if items.is_empty() {
            return Err("empty menu".into());
        }
        Ok(items)
    }
}

/// Parses the subset of the rc grammar that `shdoclc.rc` uses.
pub fn parse_source(source: &str, defines: &BTreeMap<String, i64>) -> Result<Source> {
    let mut p = Parser {
        toks: tokens(source)?,
        at: 0,
        defines,
    };
    let (mut language, mut strings, mut menu, mut html) = (false, BTreeMap::new(), None, None);
    while p.peek().is_some() {
        let w = p.word()?;
        if w == "LANGUAGE" {
            let primary = p.word()?;
            p.expect(Tok::Comma)?;
            let sub = p.word()?;
            if language || primary != "LANG_ENGLISH" || sub != "SUBLANG_DEFAULT" {
                return Err("only one LANG_ENGLISH, SUBLANG_DEFAULT block is supported".into());
            }
            language = true;
            continue;
        }
        if !language {
            return Err("resource before LANGUAGE".into());
        }
        if w == "STRINGTABLE" {
            p.expect(Tok::Open)?;
            while p.peek() != Some(&Tok::Close) {
                let id = p.id()?;
                p.skip_comma();
                let text = p.string()?;
                if strings.insert(id, text).is_some() {
                    return Err(format!("duplicate string {id}"));
                }
            }
            p.expect(Tok::Close)?;
            continue;
        }
        match p.word()?.as_str() {
            "MENU" if menu.is_none() => {
                let id = *defines
                    .get(&w)
                    .ok_or_else(|| format!("undefined menu {w}"))?;
                let id = u16::try_from(id).map_err(|_| "menu id")?;
                menu = Some((id, p.items()?));
            }
            "HTML" if html.is_none() => {
                if p.string()? != "ERROR.HTM" || defines.contains_key(&w) {
                    return Err("unexpected HTML resource".into());
                }
                html = Some(w.to_ascii_uppercase());
            }
            other => return Err(format!("unsupported resource {w} {other}")),
        }
    }
    let (menu_id, menu) = menu.ok_or("no menu")?;
    Ok(Source {
        strings,
        menu_id,
        menu,
        html_name: html.ok_or("no HTML")?,
    })
}

pub fn source() -> Result<Source> {
    parse_source(RC_SOURCE, &defines(&[MSHTMCID_HEADER, RC_HEADER])?)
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
    if !raw
        .chars()
        .all(|c| (' '..='\x7f').contains(&c) || c == '\t' || c == '\n')
    {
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

fn put_wide(out: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
}

fn menu_items(
    out: &mut Vec<u8>,
    items: &[MenuItem],
    catalog: Option<&Catalog>,
    found: &mut usize,
) -> Result<()> {
    for (i, item) in items.iter().enumerate() {
        let end = if i + 1 == items.len() { MF_END } else { 0 };
        match item {
            MenuItem::Separator => {
                for v in [end, 0, 0] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            MenuItem::Command { text, id } => {
                out.extend_from_slice(&end.to_le_bytes());
                out.extend_from_slice(&id.to_le_bytes());
                put_wide(out, &translate(text, catalog, found)?);
                out.extend_from_slice(&[0, 0]);
            }
            MenuItem::Popup { text, items } => {
                out.extend_from_slice(&(MF_POPUP | end).to_le_bytes());
                put_wide(out, &translate(text, catalog, found)?);
                out.extend_from_slice(&[0, 0]);
                menu_items(out, items, catalog, found)?;
            }
        }
    }
    Ok(())
}

/// `menu2res` for a normal MENU: zero header, then the item tree.
pub fn menu_data(items: &[MenuItem], catalog: Option<&Catalog>) -> Result<(Vec<u8>, usize)> {
    let mut out = vec![0; 4];
    let mut found = 0;
    menu_items(&mut out, items, catalog, &mut found)?;
    Ok((out, found))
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
                let units = text.encode_utf16().count();
                data.extend_from_slice(&(units as u16).to_le_bytes());
                put_wide(&mut data, &text);
            }
            Ok((block + 1, data, found))
        })
        .collect()
}

/// Translatable resources of one language, each with its translated count.
fn translatable(source: &Source, catalog: Option<&Catalog>) -> Result<Vec<(Resource, usize)>> {
    let mut out = Vec::new();
    let (menu, found) = menu_data(&source.menu, catalog)?;
    out.push((
        Resource {
            kind: RT_MENU,
            name: ResName::Id(source.menu_id),
            language: LANG_ENGLISH_US,
            data: menu,
        },
        found,
    ));
    for (name, data, found) in string_blocks(&source.strings, catalog)? {
        out.push((
            Resource {
                kind: RT_STRING,
                name: ResName::Id(name),
                language: LANG_ENGLISH_US,
                data,
            },
            found,
        ));
    }
    Ok(out)
}

/// Every resource with its `.res` version: translations (LINGUAS order, version
/// 1 for 0x0409, else `u32::MAX`), then originals not replaced (version 0).
pub fn versioned_resources() -> Result<Vec<(Resource, u32)>> {
    let source = source()?;
    let mut out = Vec::new();
    for t in parse_translations(TRANSLATIONS)? {
        let version = if t.language == LANG_ENGLISH_US {
            1
        } else {
            u32::MAX
        };
        for (mut r, found) in translatable(&source, Some(&t.texts))? {
            if found > 0 {
                r.language = t.language;
                out.push((r, version));
            }
        }
    }
    let mut originals: Vec<Resource> = translatable(&source, None)?
        .into_iter()
        .map(|r| r.0)
        .collect();
    originals.push(Resource {
        kind: RT_HTML,
        name: ResName::Name(source.html_name.clone()),
        language: LANG_ENGLISH_US,
        data: ERROR_HTM.to_vec(),
    });
    for r in originals {
        let replaced = out
            .iter()
            .any(|(t, _)| (t.kind, &t.name, t.language) == (r.kind, &r.name, r.language));
        if !replaced {
            out.push((r, 0));
        }
    }
    Ok(out)
}

/// The resources in PE directory order (type, name, language).
pub fn resources() -> Result<Vec<Resource>> {
    let mut out: Vec<Resource> = versioned_resources()?.into_iter().map(|r| r.0).collect();
    out.sort_by(|a, b| (a.kind, &a.name, a.language).cmp(&(b.kind, &b.name, b.language)));
    Ok(out)
}

/// A Win32 `.res` file: the null header, then every resource.
pub fn res_file() -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let entry =
        |out: &mut Vec<u8>, kind: u16, name: &ResName, lang: u16, version: u32, data: &[u8]| {
            let mut header = Vec::new();
            for v in [0xffff, kind] {
                header.extend_from_slice(&u16::to_le_bytes(v));
            }
            match name {
                ResName::Id(id) => {
                    for v in [0xffff, *id] {
                        header.extend_from_slice(&v.to_le_bytes());
                    }
                }
                ResName::Name(s) => {
                    put_wide(&mut header, s);
                    header.extend_from_slice(&[0, 0]);
                }
            }
            header.resize((8 + header.len()).next_multiple_of(4) - 8, 0);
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
    entry(&mut out, 0, &ResName::Id(0), 0, 0, &[]);
    for (r, version) in versioned_resources()? {
        entry(&mut out, r.kind, &r.name, r.language, version, &r.data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_has_three_strings_twelve_popups_and_error_htm() {
        let s = source().unwrap();
        assert_eq!(
            s.strings.keys().copied().collect::<Vec<_>>(),
            [2213, 8403, 8404]
        );
        assert_eq!(s.strings[&8404], "#msgctxt#do not translate#&u&b&d");
        assert_eq!(s.menu_id, 24641);
        assert_eq!(s.menu.len(), 12);
        assert!(s
            .menu
            .iter()
            .all(|i| matches!(i, MenuItem::Popup { text, .. } if text.is_empty())));
        assert_eq!(s.html_name, "ERROR.HTM");
        assert_eq!(ERROR_HTM.len(), 452);
    }

    #[test]
    fn menu_layout_follows_menu2res() {
        let items = vec![
            MenuItem::Command {
                text: "&A".into(),
                id: 7,
            },
            MenuItem::Separator,
            MenuItem::Popup {
                text: "P".into(),
                items: vec![MenuItem::Command {
                    text: "x".into(),
                    id: 9,
                }],
            },
        ];
        let (data, found) = menu_data(&items, None).unwrap();
        assert_eq!(found, 0);
        let words: Vec<u16> = data
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(
            words,
            [0, 0, 0, 7, 0x26, 0x41, 0, 0, 0, 0, 0x90, 0x50, 0, 0x80, 9, 0x78, 0]
        );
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
    fn resources_cover_118_leaves_and_drop_replaced_originals() {
        let all = resources().unwrap();
        assert_eq!(all.len(), 118);
        let count = |kind, name: ResName| {
            all.iter()
                .filter(|r| r.kind == kind && r.name == name)
                .count()
        };
        assert_eq!(count(RT_MENU, ResName::Id(24641)), 48);
        assert_eq!(count(RT_STRING, ResName::Id(139)), 35);
        assert_eq!(count(RT_STRING, ResName::Id(526)), 34);
        assert_eq!(count(RT_HTML, ResName::Name("ERROR.HTM".into())), 1);
        let versioned = versioned_resources().unwrap();
        assert!(versioned.iter().all(|(r, v)| *v != 0 || r.kind == RT_HTML));
        assert!(all.iter().all(|r| !String::from_utf16_lossy(
            &r.data
                .chunks(2)
                .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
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
            assert_eq!(header % 4, 0);
            at += (header + size).next_multiple_of(4);
            count += 1;
        }
        assert_eq!((at, count), (res.len(), 119));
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
        let d = defines(&["#define A 1\n#define B 70000\n"]).unwrap();
        for bad in [
            "STRINGTABLE { A \"x\" }",
            "LANGUAGE LANG_GERMAN, SUBLANG_DEFAULT",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { A \"a\\n\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE { C \"x\" }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nA MENU { MENUITEM \"x\", B }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nA MENU { MENUITEM \"x\", A GRAYED }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nA MENU { }",
            "LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT /* open",
        ] {
            assert!(parse_source(bad, &d).is_err(), "{bad:?}");
        }
        assert!(defines(&["#define A 1\n#define A 2\n"]).is_err());
        assert_eq!(split_context("#msgctxt#c#id"), (Some("c"), "id"));
        assert_eq!(split_context("#msgctxt#c"), (None, "#msgctxt#c"));
    }
}
