//! Independent derivation of mferror's message tables from the pinned Wine
//! sources in `target/wine` (`dlls/mferror/mferror.mc`, `po/*.po`), following
//! `tools/wmc/{mcl.c,po.c,write.c}`. Shares no code with the runtime crate.
use std::{collections::BTreeMap, fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// `get_language_from_name(unix_to_win_locale(po))` for every po file that
/// translates at least one mferror message (others are never emitted).
pub const LANGUAGES: [(&str, u16); 33] = [
    ("ar", 0x0001),
    ("ast", 0x8026),
    ("ca", 0x0003),
    ("cs", 0x0005),
    ("da", 0x0006),
    ("de", 0x0007),
    ("en", 0x0009),
    ("en_US", 0x0409),
    ("es", 0x000a),
    ("fi", 0x000b),
    ("fr", 0x000c),
    ("hr", 0x001a),
    ("hu", 0x000e),
    ("it", 0x0010),
    ("ja", 0x0011),
    ("ka", 0x0037),
    ("ko", 0x0012),
    ("lt", 0x0027),
    ("nb_NO", 0x0414),
    ("nl", 0x0013),
    ("pl", 0x0015),
    ("pt_BR", 0x0416),
    ("pt_PT", 0x0816),
    ("ro", 0x0018),
    ("ru", 0x0019),
    ("si", 0x005b),
    ("sk", 0x001b),
    ("sl", 0x0024),
    ("sv", 0x001d),
    ("tr", 0x001f),
    ("uk", 0x0022),
    ("zh_CN", 0x0804),
    ("zh_TW", 0x0404),
];

pub struct Derived {
    /// (po name, LANGID, translated id -> text), LINGUAS order, found >= 1.
    pub translations: Vec<(String, u16, BTreeMap<u32, String>)>,
    /// (LANGID, table bytes), wmc order, duplicate 0x0409 original dropped.
    pub tables: Vec<(u16, Vec<u8>)>,
    /// (id, English text) in ascending id order.
    pub english: Vec<(u32, String)>,
}

fn mc(text: &str) -> Result<Vec<(u32, String)>> {
    let mut out = Vec::new();
    let (mut id, mut severity) = (None, None);
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(v) = line.strip_prefix("MessageId=") {
            id = Some(v.parse::<u32>().map_err(|e| e.to_string())?);
        } else if let Some(v) = line.strip_prefix("Severity=") {
            severity = Some(match v {
                "Error" => 3u32,
                "Success" => 0,
                _ => return Err(format!("severity {v}")),
            });
        } else if line == "Language=ENU" {
            let mut body = String::new();
            for l in lines.by_ref() {
                if l == "." {
                    break;
                }
                body.push_str(l);
                body.push('\n');
            }
            let (Some(i), Some(s)) = (id.take(), severity.take()) else {
                return Err("message without id or severity".into());
            };
            out.push(((s << 30) | (0xd << 16) | i, body));
        }
    }
    out.sort_by_key(|m| m.0);
    Ok(out)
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

/// msgfmt's catalog: non-fuzzy, non-obsolete entries without context and
/// with a non-empty msgstr (po.c ignores empty strings).
fn po(text: &str) -> Result<BTreeMap<String, String>> {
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
        let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.as_str());
        if fuzzy || get("msgctxt").is_some() || get("msgid_plural").is_some() {
            continue;
        }
        if let (Some(id), Some(s)) = (get("msgid"), get("msgstr")) {
            if !s.is_empty() {
                out.insert(id.to_owned(), s.to_owned());
            }
        }
    }
    Ok(out)
}

pub fn table(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut blocks: Vec<(u32, u32, usize)> = Vec::new();
    let mut body = Vec::new();
    let mut offsets = Vec::new();
    for (i, (id, _)) in entries.iter().enumerate() {
        match blocks.last_mut() {
            Some(b) if b.1 + 1 == *id => b.1 = *id,
            _ => blocks.push((*id, *id, i)),
        }
    }
    for (_, text) in entries {
        offsets.push(body.len());
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let len = (2 * units.len() + 3) & !3;
        body.extend_from_slice(&((len + 4) as u16).to_le_bytes());
        body.extend_from_slice(&[1, 0]);
        let end = body.len() + len;
        for u in units {
            body.extend_from_slice(&u.to_le_bytes());
        }
        body.resize(end, 0);
    }
    let base = 4 + 12 * blocks.len();
    let mut out = (blocks.len() as u32).to_le_bytes().to_vec();
    for (lo, hi, first) in &blocks {
        for v in [*lo, *hi, (base + offsets[*first]) as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.extend_from_slice(&body);
    out
}

pub fn derive(cache: &Path) -> Result<Derived> {
    let read = |p: &str| {
        fs::read_to_string(cache.join(p)).map_err(|e| format!("{}: {e}", cache.join(p).display()))
    };
    let english = mc(&read("dlls/mferror/mferror.mc")?)?;
    let mut names: Vec<String> = fs::read_dir(cache.join("po"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".po").map(str::to_owned))
        .collect();
    names.sort();
    let mut translations = Vec::new();
    let mut tables = Vec::new();
    for name in names {
        let catalog = po(&read(&format!("po/{name}.po"))?)?;
        let found: BTreeMap<u32, String> = english
            .iter()
            .filter_map(|(id, text)| catalog.get(text).map(|t| (*id, t.clone())))
            .collect();
        if found.is_empty() {
            continue;
        }
        let language = LANGUAGES
            .iter()
            .find(|l| l.0 == name)
            .ok_or_else(|| format!("no LANGID for translated po {name}"))?
            .1;
        let entries: Vec<(u32, &str)> = english
            .iter()
            .map(|(id, text)| (*id, found.get(id).unwrap_or(text).as_str()))
            .collect();
        tables.push((language, table(&entries)));
        translations.push((name, language, found));
    }
    if !tables.iter().any(|t| t.0 == 0x0409) {
        let entries: Vec<(u32, &str)> = english.iter().map(|(i, t)| (*i, t.as_str())).collect();
        tables.push((0x0409, table(&entries)));
    }
    Ok(Derived {
        translations,
        tables,
        english,
    })
}

/// The `translations.tsv` text the runtime crate must carry.
pub fn tsv(d: &Derived) -> String {
    let mut s = String::from(
        "# Wine 11.22 (9f8c4ae4d35c7ff4153267aba9618c026f5f5583) po/*.po translations of\n\
         # dlls/mferror/mferror.mc: non-fuzzy, non-obsolete, context-free, non-empty msgstr.\n\
         # Columns: po name, LANGID (hex), message id (hex), msgstr with \\n \\t \\\\ escapes.\n",
    );
    for (name, language, found) in &d.translations {
        for (id, text) in found {
            let text = text
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\t', "\\t");
            s.push_str(&format!("{name}\t{language:04x}\t{id:08x}\t{text}\n"));
        }
    }
    s
}

#[cfg(test)]
mod checks {
    use super::*;

    #[test]
    fn po_parser_follows_msgfmt_selection() {
        let text = "msgid \"\"\nmsgstr \"header\"\n\n\
                    #: a\nmsgid \"A\\n\"\nmsgstr \"B\\n\"\n\n\
                    #, fuzzy\nmsgid \"C\"\nmsgstr \"D\"\n\n\
                    msgctxt \"x\"\nmsgid \"E\"\nmsgstr \"F\"\n\n\
                    msgid \"G\"\nmsgstr \"\"\n\n\
                    #~ msgid \"H\"\n#~ msgstr \"I\"\n\n\
                    msgid \"J\"\n\"K\"\nmsgstr \"L\"\n\"M\\\"\"\n";
        let c = po(text).unwrap();
        assert_eq!(c.get("A\n").map(String::as_str), Some("B\n"));
        assert_eq!(c.get("JK").map(String::as_str), Some("LM\""));
        for absent in ["C", "E", "G", "H"] {
            assert!(!c.contains_key(absent), "{absent}");
        }
        assert!(po("msgid \"\\q\"\nmsgstr \"x\"\n").is_err());
    }

    #[test]
    fn table_matches_output_bin_data_layout() {
        let t = table(&[(3, "x"), (4, ""), (9, "ab\n")]);
        assert_eq!(&t[..4], &[2, 0, 0, 0]);
        assert_eq!(u32::from_le_bytes(t[12..16].try_into().unwrap()), 28);
        assert_eq!(u32::from_le_bytes(t[24..28].try_into().unwrap()), 28 + 16);
        assert_eq!(t.len(), 28 + 8 + 8 + 12);
    }
}
