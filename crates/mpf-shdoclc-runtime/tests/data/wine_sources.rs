//! Independent derivation of shdoclc's resource leaves from the pinned Wine
//! sources in `target/wine` (`dlls/shdoclc/*`, `include/mshtmcid.h`,
//! `po/*.po`), following `tools/wrc/{parser.y,po.c,genres.c}` and
//! `tools/winebuild/res32.c`. Shares no code with the runtime crate.
use std::{collections::BTreeMap, fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// `get_language_from_name(unix_to_win_locale(po))` for po files that
/// translate at least one shdoclc string (unused entries are never emitted).
/// The builtin's enumerated leaf languages confirm the values that are used.
pub const LANGUAGES: [(&str, u16); 48] = [
    ("ar", 0x0001),
    ("ast", 0x8026),
    ("bg", 0x0002),
    ("ca", 0x0003),
    ("cs", 0x0005),
    ("da", 0x0006),
    ("de", 0x0007),
    ("el", 0x0008),
    ("en", 0x0009),
    ("en_US", 0x0409),
    ("eo", 0x80f8),
    ("es", 0x000a),
    ("fi", 0x000b),
    ("fr", 0x000c),
    ("he", 0x000d),
    ("hi", 0x0039),
    ("hr", 0x001a),
    ("hu", 0x000e),
    ("it", 0x0010),
    ("ja", 0x0011),
    ("ka", 0x0037),
    ("ko", 0x0012),
    ("lt", 0x0027),
    ("ml", 0x004c),
    ("nb_NO", 0x0414),
    ("nl", 0x0013),
    ("or", 0x0048),
    ("pa", 0x0046),
    ("pl", 0x0015),
    ("pt_BR", 0x0416),
    ("pt_PT", 0x0816),
    ("rm", 0x0017),
    ("ro", 0x0018),
    ("ru", 0x0019),
    ("si", 0x005b),
    ("sk", 0x001b),
    ("sl", 0x0024),
    ("sr_RS@cyrillic", 0x281a),
    ("sr_RS@latin", 0x241a),
    ("sv", 0x001d),
    ("ta", 0x0049),
    ("te", 0x004a),
    ("th", 0x001e),
    ("tr", 0x001f),
    ("uk", 0x0022),
    ("wa", 0x82c1),
    ("zh_CN", 0x0804),
    ("zh_TW", 0x0404),
];

/// `unix_to_win_locale` for the po names used here.
pub fn win_locale(po: &str) -> Result<String> {
    let (base, modifier) = po.split_once('@').map_or((po, None), |(b, m)| (b, Some(m)));
    let (lang, country) = base
        .split_once('_')
        .map_or((base, None), |(l, c)| (l, Some(c)));
    let mut name = lang.to_owned();
    match modifier {
        None => {}
        Some("cyrillic") => name.push_str("-Cyrl"),
        Some("latin") => name.push_str("-Latn"),
        Some(m) => return Err(format!("unhandled modifier {m}")),
    }
    if let Some(c) = country {
        name.push('-');
        name.push_str(c);
    }
    Ok(name)
}

pub type Key = (Option<String>, String);

/// A resource leaf: type, name (`#N` for IDs), language, data.
pub type Leaf = (u16, String, u16, Vec<u8>);

pub struct Derived {
    /// (po name, LANGID, translated (msgctxt, msgid) -> msgstr), LINGUAS order.
    pub translations: Vec<(String, u16, BTreeMap<Key, String>)>,
    /// All leaves in PE directory order.
    pub leaves: Vec<Leaf>,
}

/// PE order: named entries before IDs, IDs ascending.
pub fn name_key(name: &str) -> (u8, u32, String) {
    match name.strip_prefix('#').and_then(|n| n.parse::<u32>().ok()) {
        Some(id) => (1, id, String::new()),
        None => (0, 0, name.to_owned()),
    }
}

fn defines(texts: &[String]) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for line in texts.iter().flat_map(|t| t.lines()) {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("#define") {
            continue;
        }
        if let (Some(name), Some(value), None) = (parts.next(), parts.next(), parts.next()) {
            if let Ok(v) = value.parse::<u32>() {
                out.insert(name.to_owned(), v);
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
enum T {
    W(String),
    S(String),
    P(char),
}

fn lex(text: &str) -> Result<Vec<T>> {
    let mut clean = String::new();
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once("/*") {
        clean.push_str(head);
        rest = tail.split_once("*/").ok_or("open comment")?.1;
    }
    clean.push_str(rest);
    let mut out = Vec::new();
    for line in clean.lines().filter(|l| !l.starts_with('#')) {
        let b: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            if c.is_whitespace() {
                i += 1;
            } else if "{},".contains(c) {
                out.push(T::P(c));
                i += 1;
            } else if c == '"' {
                let mut s = String::new();
                i += 1;
                loop {
                    match b.get(i) {
                        Some('"') if b.get(i + 1) == Some(&'"') => {
                            s.push('"');
                            i += 2;
                        }
                        Some('"') => break,
                        Some('\\') | None => return Err(format!("string in {line:?}")),
                        Some(c) => {
                            s.push(*c);
                            i += 1;
                        }
                    }
                }
                out.push(T::S(s));
                i += 1;
            } else {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || "_.".contains(b[i])) {
                    i += 1;
                }
                if start == i {
                    return Err(format!("character {c:?}"));
                }
                out.push(T::W(b[start..i].iter().collect()));
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
enum Item {
    Sep,
    Cmd(String, u16),
    Pop(String, Vec<Item>),
}

struct Rc {
    strings: BTreeMap<u32, String>,
    menu: (u16, Vec<Item>),
    html: (String, String),
}

fn rc(text: &str, ids: &BTreeMap<String, u32>) -> Result<Rc> {
    let t = lex(text)?;
    let id = |w: &T| -> Result<u32> {
        match w {
            T::W(n) => ids.get(n).copied().ok_or_else(|| format!("id {n}")),
            other => Err(format!("id token {other:?}")),
        }
    };
    fn items(t: &[T], i: &mut usize, id: &dyn Fn(&T) -> Result<u32>) -> Result<Vec<Item>> {
        if t.get(*i) != Some(&T::P('{')) {
            return Err("menu body".into());
        }
        *i += 1;
        let mut out = Vec::new();
        while t.get(*i) != Some(&T::P('}')) {
            match (t.get(*i), t.get(*i + 1)) {
                (Some(T::W(k)), Some(T::W(s))) if k == "MENUITEM" && s == "SEPARATOR" => {
                    out.push(Item::Sep);
                    *i += 2;
                }
                (Some(T::W(k)), Some(T::S(s))) if k == "MENUITEM" => {
                    *i += 2;
                    if t.get(*i) == Some(&T::P(',')) {
                        *i += 1;
                    }
                    let v = id(t.get(*i).ok_or("menu id")?)?;
                    out.push(Item::Cmd(
                        s.clone(),
                        u16::try_from(v).map_err(|e| e.to_string())?,
                    ));
                    *i += 1;
                }
                (Some(T::W(k)), Some(T::S(s))) if k == "POPUP" => {
                    *i += 2;
                    let inner = items(t, i, id)?;
                    out.push(Item::Pop(s.clone(), inner));
                }
                other => return Err(format!("menu item {other:?}")),
            }
        }
        *i += 1;
        Ok(out)
    }
    let (mut i, mut strings, mut menu, mut html) = (0, BTreeMap::new(), None, None);
    while i < t.len() {
        match (&t[i], t.get(i + 1)) {
            (T::W(k), _) if k == "LANGUAGE" => {
                if t.get(i + 1..i + 4)
                    != Some(&[
                        T::W("LANG_ENGLISH".into()),
                        T::P(','),
                        T::W("SUBLANG_DEFAULT".into()),
                    ])
                {
                    return Err("language".into());
                }
                i += 4;
            }
            (T::W(k), Some(T::P('{'))) if k == "STRINGTABLE" => {
                i += 2;
                while t.get(i) != Some(&T::P('}')) {
                    let v = id(t.get(i).ok_or("string id")?)?;
                    i += 1;
                    if t.get(i) == Some(&T::P(',')) {
                        i += 1;
                    }
                    let Some(T::S(s)) = t.get(i) else {
                        return Err("string".into());
                    };
                    strings.insert(v, s.clone());
                    i += 1;
                }
                i += 1;
            }
            (T::W(name), Some(T::W(k))) if k == "MENU" => {
                let v = id(&T::W(name.clone()))?;
                i += 2;
                menu = Some((
                    u16::try_from(v).map_err(|e| e.to_string())?,
                    items(&t, &mut i, &id)?,
                ));
            }
            (T::W(name), Some(T::W(k))) if k == "HTML" => {
                let Some(T::S(file)) = t.get(i + 2) else {
                    return Err("html file".into());
                };
                html = Some((name.to_uppercase(), file.clone()));
                i += 3;
            }
            other => return Err(format!("rc statement {other:?}")),
        }
    }
    Ok(Rc {
        strings,
        menu: menu.ok_or("menu")?,
        html: html.ok_or("html")?,
    })
}

fn unquote(s: &str) -> Result<String> {
    let inner = s
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| format!("unquoted po string {s:?}"))?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next() {
            Some('n') => '\n',
            Some('t') => '\t',
            Some('r') => '\r',
            Some('"') => '"',
            Some('\\') => '\\',
            other => return Err(format!("po escape {other:?}")),
        });
    }
    Ok(out)
}

/// msgfmt's catalog: non-fuzzy, non-obsolete, singular entries with a
/// non-empty msgstr, keyed by (msgctxt, msgid).
fn po(text: &str) -> Result<BTreeMap<Key, String>> {
    let mut out = BTreeMap::new();
    for entry in text.split("\n\n") {
        let mut fuzzy = false;
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in entry.lines() {
            if line.starts_with("#~") {
                fields.clear();
                break;
            } else if let Some(flags) = line.strip_prefix("#,") {
                fuzzy |= flags.split(',').any(|f| f.trim() == "fuzzy");
            } else if line.starts_with('#') || line.is_empty() {
            } else if line.starts_with('"') {
                let last = fields.last_mut().ok_or("continuation without keyword")?;
                last.1.push_str(&unquote(line)?);
            } else {
                let (key, value) = line
                    .split_once(' ')
                    .ok_or_else(|| format!("po line {line:?}"))?;
                fields.push((key.to_owned(), unquote(value)?));
            }
        }
        let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone());
        if fuzzy || get("msgid_plural").is_some() {
            continue;
        }
        if let (Some(id), Some(s)) = (get("msgid"), get("msgstr")) {
            if !s.is_empty() && !id.is_empty() {
                out.insert((get("msgctxt"), id), s);
            }
        }
    }
    Ok(out)
}

/// `translate_string` with a loaded catalog; `None` keeps the raw source.
fn tr(raw: &str, catalog: Option<&BTreeMap<Key, String>>, found: &mut u32) -> String {
    let Some(catalog) = catalog else {
        return raw.to_owned();
    };
    if raw.is_empty() {
        return String::new();
    }
    let (context, id) = match raw
        .strip_prefix("#msgctxt#")
        .and_then(|r| r.split_once('#'))
    {
        Some((c, id)) => (Some(c.to_owned()), id),
        None => (None, raw),
    };
    match catalog.get(&(context, id.to_owned())) {
        Some(s) => {
            *found += 1;
            s.clone()
        }
        None => id.to_owned(),
    }
}

fn wide(out: &mut Vec<u8>, s: &str) {
    out.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
}

fn menu(items: &[Item], cat: Option<&BTreeMap<Key, String>>, found: &mut u32, out: &mut Vec<u8>) {
    for (n, item) in items.iter().enumerate() {
        let end: u16 = if n + 1 == items.len() { 0x80 } else { 0 };
        match item {
            Item::Sep => out.extend([end.to_le_bytes(), [0; 2], [0; 2]].concat()),
            Item::Cmd(s, id) => {
                out.extend(end.to_le_bytes());
                out.extend(id.to_le_bytes());
                wide(out, &tr(s, cat, found));
                out.extend([0, 0]);
            }
            Item::Pop(s, inner) => {
                out.extend((0x10 | end).to_le_bytes());
                wide(out, &tr(s, cat, found));
                out.extend([0, 0]);
                menu(inner, cat, found, out);
            }
        }
    }
}

/// (type, name, data, found) for the menu and each string block.
fn translatable(src: &Rc, cat: Option<&BTreeMap<Key, String>>) -> Vec<(u16, String, Vec<u8>, u32)> {
    let mut out = Vec::new();
    let mut found = 0;
    let mut data = vec![0; 4];
    menu(&src.menu.1, cat, &mut found, &mut data);
    out.push((4, format!("#{}", src.menu.0), data, found));
    let mut blocks: BTreeMap<u32, Vec<(u32, &String)>> = BTreeMap::new();
    for (id, s) in &src.strings {
        blocks.entry(id / 16).or_default().push((id % 16, s));
    }
    for (block, entries) in blocks {
        let (mut data, mut found) = (Vec::new(), 0);
        for j in 0..16 {
            let s = entries
                .iter()
                .find(|e| e.0 == j)
                .map(|e| tr(e.1, cat, &mut found))
                .unwrap_or_default();
            data.extend((s.encode_utf16().count() as u16).to_le_bytes());
            wide(&mut data, &s);
        }
        out.push((6, format!("#{}", block + 1), data, found));
    }
    out
}

pub fn derive(cache: &Path) -> Result<Derived> {
    let read = |p: &str| {
        fs::read_to_string(cache.join(p)).map_err(|e| format!("{}: {e}", cache.join(p).display()))
    };
    let ids = defines(&[read("include/mshtmcid.h")?, read("dlls/shdoclc/shdoclc.h")?]);
    let src = rc(&read("dlls/shdoclc/shdoclc.rc")?, &ids)?;
    let mut names: Vec<String> = fs::read_dir(cache.join("po"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".po").map(str::to_owned))
        .collect();
    names.sort();
    let mut translations = Vec::new();
    // (type, name, lang) -> (version, data); res32.c keeps the higher version.
    type LeafKey = (u16, (u8, u32, String), u16);
    let mut leaves: BTreeMap<LeafKey, (i64, String, Vec<u8>)> = BTreeMap::new();
    let mut add = |kind: u16, name: String, lang: u16, version: i64, data: Vec<u8>| {
        let key = (kind, name_key(&name), lang);
        if leaves.get(&key).is_none_or(|old| old.0 < version) {
            leaves.insert(key, (version, name, data));
        }
    };
    for name in names {
        let catalog = po(&read(&format!("po/{name}.po"))?)?;
        let resources = translatable(&src, Some(&catalog));
        if resources.iter().all(|r| r.3 == 0) {
            continue;
        }
        let language = LANGUAGES
            .iter()
            .find(|l| l.0 == name)
            .ok_or_else(|| format!("no LANGID for translated po {name}"))?
            .1;
        let version = if language == 0x0409 { 1 } else { -1 };
        for (kind, rname, data, found) in resources {
            if found > 0 {
                add(kind, rname, language, version, data);
            }
        }
        let used: BTreeMap<Key, String> = catalog
            .into_iter()
            .filter(|(k, _)| {
                src.strings
                    .values()
                    .chain(texts(&src.menu.1).iter())
                    .any(|raw| {
                        let mut n = 0;
                        let single: BTreeMap<Key, String> =
                            [(k.clone(), String::from("x"))].into_iter().collect();
                        tr(raw, Some(&single), &mut n);
                        n == 1
                    })
            })
            .collect();
        translations.push((name, language, used));
    }
    for (kind, rname, data, _) in translatable(&src, None) {
        add(kind, rname, 0x0409, 0, data);
    }
    let html = fs::read(cache.join("dlls/shdoclc").join(&src.html.1)).map_err(|e| e.to_string())?;
    add(23, src.html.0.clone(), 0x0409, 0, html);
    Ok(Derived {
        translations,
        leaves: leaves
            .into_iter()
            .map(|((kind, _, lang), (_, name, data))| (kind, name, lang, data))
            .collect(),
    })
}

fn texts(items: &[Item]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Sep => {}
            Item::Cmd(s, _) => out.push(s.clone()),
            Item::Pop(s, inner) => {
                out.push(s.clone());
                out.extend(texts(inner));
            }
        }
    }
    out
}

/// The `translations.tsv` text the runtime crate must carry.
pub fn tsv(d: &Derived) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace('\t', "\\t")
    };
    let mut s = String::from(
        "# Wine 11.22 (9f8c4ae4d35c7ff4153267aba9618c026f5f5583) po/*.po translations of\n\
         # dlls/shdoclc/shdoclc.rc strings: non-fuzzy, non-obsolete, non-empty msgstr.\n\
         # Columns: po name, LANGID (hex), msgctxt (empty: none), msgid, msgstr; \\n \\t \\\\ escapes.\n",
    );
    for (name, language, used) in &d.translations {
        for ((context, id), text) in used {
            s.push_str(&format!(
                "{name}\t{language:04x}\t{}\t{}\t{}\n",
                esc(context.as_deref().unwrap_or("")),
                esc(id),
                esc(text)
            ));
        }
    }
    s
}

#[cfg(test)]
mod checks {
    use super::*;

    #[test]
    fn po_parser_keeps_contexts_and_follows_msgfmt_selection() {
        let text = "msgid \"\"\nmsgstr \"header\"\n\n\
                    msgid \"A\"\nmsgstr \"B\"\n\n\
                    #, fuzzy\nmsgid \"C\"\nmsgstr \"D\"\n\n\
                    msgctxt \"x\"\nmsgid \"E\"\nmsgstr \"F\"\n\n\
                    msgid \"G\"\nmsgstr \"\"\n\n\
                    #~ msgid \"H\"\n#~ msgstr \"I\"\n";
        let c = po(text).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[&(None, "A".into())], "B");
        assert_eq!(c[&(Some("x".into()), "E".into())], "F");
    }

    #[test]
    fn translation_strips_contexts_and_counts_hits() {
        let mut cat = BTreeMap::new();
        cat.insert((Some("c".into()), "id".into()), "T".to_owned());
        let mut n = 0;
        assert_eq!(tr("#msgctxt#c#id", Some(&cat), &mut n), "T");
        assert_eq!(tr("#msgctxt#d#id", Some(&cat), &mut n), "id");
        assert_eq!(tr("id", Some(&cat), &mut n), "id");
        assert_eq!(tr("#msgctxt#c#id", None, &mut n), "#msgctxt#c#id");
        assert_eq!(n, 1);
        assert_eq!(win_locale("sr_RS@cyrillic").unwrap(), "sr-Cyrl-RS");
        assert_eq!(win_locale("pt_BR").unwrap(), "pt-BR");
        assert_eq!(win_locale("eo").unwrap(), "eo");
        assert!(win_locale("x@y").is_err());
        assert!(name_key("ERROR.HTM") < name_key("#4"));
        assert!(name_key("#4") < name_key("#139"));
    }
}
