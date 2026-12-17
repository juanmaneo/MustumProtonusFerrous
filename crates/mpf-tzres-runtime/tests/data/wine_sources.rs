//! Independent derivation of tzres's resource leaves from the pinned Wine
//! sources in `target/wine` (`dlls/tzres/tzres.rc`, `po/*.po`), following
//! `tools/wrc/{parser.y,po.c,genres.c}` and `tools/winebuild/res32.c`. Shares
//! no code with the runtime crate.
use std::{collections::BTreeMap, fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// `get_language_from_name(unix_to_win_locale(po))` for po files; a 48-entry
/// superset of the languages that translate a tzres string (unused entries
/// are never emitted). The builtin's enumerated leaf languages confirm the
/// values that are used.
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

/// A resource leaf: type, name (`#N`), language, data.
pub type Leaf = (u16, String, u16, Vec<u8>);

pub struct Derived {
    /// (po name, LANGID, translated (msgctxt, msgid) -> msgstr), LINGUAS order.
    pub translations: Vec<(String, u16, BTreeMap<Key, String>)>,
    /// English rc strings by ID.
    pub english: BTreeMap<u32, String>,
    /// All leaves in PE directory order.
    pub leaves: Vec<Leaf>,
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

/// The single English STRINGTABLE with literal numeric IDs.
fn rc(text: &str) -> Result<BTreeMap<u32, String>> {
    let t = lex(text)?;
    let (mut i, mut strings, mut language) = (0, BTreeMap::new(), false);
    while i < t.len() {
        match (&t[i], t.get(i + 1)) {
            (T::W(k), _) if k == "LANGUAGE" && !language => {
                if t.get(i + 1..i + 4)
                    != Some(&[
                        T::W("LANG_ENGLISH".into()),
                        T::P(','),
                        T::W("SUBLANG_DEFAULT".into()),
                    ])
                {
                    return Err("language".into());
                }
                language = true;
                i += 4;
            }
            (T::W(k), Some(T::P('{'))) if k == "STRINGTABLE" && language => {
                i += 2;
                while t.get(i) != Some(&T::P('}')) {
                    let Some(T::W(n)) = t.get(i) else {
                        return Err("string id".into());
                    };
                    let v: u32 = n.parse().map_err(|_| format!("id {n}"))?;
                    i += 1;
                    if t.get(i) == Some(&T::P(',')) {
                        i += 1;
                    }
                    let Some(T::S(s)) = t.get(i) else {
                        return Err("string".into());
                    };
                    if v > 0xffff || strings.insert(v, s.clone()).is_some() {
                        return Err(format!("string id {v}"));
                    }
                    i += 1;
                }
                i += 1;
            }
            other => return Err(format!("rc statement {other:?}")),
        }
    }
    Ok(strings)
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

/// (block name, data, found) for each string block.
fn blocks(
    strings: &BTreeMap<u32, String>,
    cat: Option<&BTreeMap<Key, String>>,
) -> Vec<(u32, Vec<u8>, u32)> {
    let mut blocks: BTreeMap<u32, Vec<(u32, &String)>> = BTreeMap::new();
    for (id, s) in strings {
        blocks.entry(id / 16).or_default().push((id % 16, s));
    }
    let mut out = Vec::new();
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
        out.push((block + 1, data, found));
    }
    out
}

pub fn derive(cache: &Path) -> Result<Derived> {
    let read = |p: &str| {
        fs::read_to_string(cache.join(p)).map_err(|e| format!("{}: {e}", cache.join(p).display()))
    };
    let strings = rc(&read("dlls/tzres/tzres.rc")?)?;
    let mut names: Vec<String> = fs::read_dir(cache.join("po"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".po").map(str::to_owned))
        .collect();
    names.sort();
    let mut translations = Vec::new();
    // (block, lang) -> (version, data); res32.c keeps the higher version.
    let mut leaves: BTreeMap<(u32, u16), (i64, Vec<u8>)> = BTreeMap::new();
    let mut add = |block: u32, lang: u16, version: i64, data: Vec<u8>| {
        if leaves.get(&(block, lang)).is_none_or(|old| old.0 < version) {
            leaves.insert((block, lang), (version, data));
        }
    };
    for name in names {
        let catalog = po(&read(&format!("po/{name}.po"))?)?;
        let resources = blocks(&strings, Some(&catalog));
        if resources.iter().all(|r| r.2 == 0) {
            continue;
        }
        let language = LANGUAGES
            .iter()
            .find(|l| l.0 == name)
            .ok_or_else(|| format!("no LANGID for translated po {name}"))?
            .1;
        let version = if language == 0x0409 { 1 } else { -1 };
        for (block, data, found) in resources {
            if found > 0 {
                add(block, language, version, data);
            }
        }
        let used: BTreeMap<Key, String> = catalog
            .into_iter()
            .filter(|(k, _)| {
                strings.values().any(|raw| {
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
    for (block, data, _) in blocks(&strings, None) {
        add(block, 0x0409, 0, data);
    }
    Ok(Derived {
        translations,
        english: strings,
        leaves: leaves
            .into_iter()
            .map(|((block, lang), (_, data))| (6, format!("#{block}"), lang, data))
            .collect(),
    })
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
         # dlls/tzres/tzres.rc strings: non-fuzzy, non-obsolete, non-empty msgstr.\n\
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
    fn rc_and_blocks_follow_wrc() {
        let s = rc("LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT\nSTRINGTABLE\n{\n 17 \"#msgctxt#c#ab\"\n 3 \"z\"\n}\n").unwrap();
        assert_eq!(s.len(), 2);
        assert!(rc("STRINGTABLE { 1 \"x\" }").is_err());
        let mut cat = BTreeMap::new();
        cat.insert((Some("c".into()), "ab".into()), "T".to_owned());
        let b = blocks(&s, Some(&cat));
        assert_eq!((b[0].0, b[0].2, b[1].0, b[1].2), (1, 0, 2, 1));
        assert_eq!(&b[1].1[2..6], &[1, 0, b'T', 0]);
        assert_eq!(blocks(&s, None)[1].1.len(), 32 + 2 * 13);
        assert_eq!(win_locale("pt_BR").unwrap(), "pt-BR");
    }
}
