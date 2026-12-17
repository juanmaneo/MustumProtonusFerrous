//! Independent derivation of apisetschema's `.apiset` section from the pinned
//! Wine sources in `target/wine` (`dlls/apisetschema/apisetschema.spec`),
//! following `tools/winebuild/parser.c` (`parse_spec_apiset`, `apiset_hash`,
//! `apiset_add_str`, `add_apiset_value`) and `tools/winebuild/spec32.c`
//! (`output_apiset_section`). Shares no code with the runtime crate or with
//! `mpf-apisetschema`.
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, String>;

/// `apiset_hash_factor` in `tools/winebuild/build.h`.
pub const HASH_FACTOR: u32 = 31;

/// One `apiset` record: its name and `[host:]target` values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub values: Vec<(Option<String>, String)>,
}

pub struct Derived {
    pub entries: Vec<Entry>,
    pub section: Vec<u8>,
}

/// The NUL-terminated pool of `apiset_add_str`: `strstr` over the whole pool
/// for the full token, otherwise append `len` bytes.
#[derive(Default)]
struct Pool(Vec<u8>);
impl Pool {
    fn add(&mut self, token: &str, len: usize) -> usize {
        let needle = token.as_bytes();
        if let Some(at) = self.0.windows(needle.len()).position(|w| w == needle) {
            return at;
        }
        let at = self.0.len();
        self.0.extend_from_slice(&needle[..len]);
        at
    }
}

fn hash_len(name: &str) -> Result<usize> {
    name.rfind('-').ok_or_else(|| format!("no '-' in {name}"))
}

fn hash(name: &str) -> Result<u32> {
    Ok(name.as_bytes()[..hash_len(name)?]
        .iter()
        .fold(0u32, |h, &c| {
            h.wrapping_mul(HASH_FACTOR).wrapping_add(u32::from(c))
        }))
}

type PoolSpan = (usize, usize);

struct Record {
    name: PoolSpan,
    hash: u32,
    hash_len: usize,
    values: Vec<(Option<PoolSpan>, PoolSpan)>,
}

pub fn derive(cache: &Path) -> Result<Derived> {
    let path = cache.join("dlls/apisetschema/apisetschema.spec");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut pool = Pool::default();
    let mut records: Vec<Record> = Vec::new();
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let tokens: Vec<&str> = line.split_ascii_whitespace().collect();
        let [directive, name, eq, values @ ..] = &tokens[..] else {
            if tokens.is_empty() {
                continue;
            }
            return Err(format!("unexpected line {line:?}"));
        };
        if *directive != "apiset" || *eq != "=" || values.len() > 3 {
            return Err(format!("unexpected line {line:?}"));
        }
        let h = hash(name)?;
        for r in &records {
            let existing = &pool.0[r.name.0..r.name.0 + r.name.1];
            if existing == name.as_bytes() || r.hash == h {
                return Err(format!("duplicate apiset {name}"));
            }
        }
        let name_off = pool.add(name, name.len());
        let mut record = Record {
            name: (name_off, name.len()),
            hash: h,
            hash_len: hash_len(name)?,
            values: Vec::new(),
        };
        let mut entry = Entry {
            name: name.to_string(),
            values: Vec::new(),
        };
        for value in values {
            match value.split_once(':') {
                Some((host, target)) => {
                    let h = pool.add(value, host.len());
                    let t = pool.add(target, target.len());
                    record
                        .values
                        .push((Some((h, host.len())), (t, target.len())));
                    entry
                        .values
                        .push((Some(host.to_string()), target.to_string()));
                }
                None => {
                    let t = pool.add(value, value.len());
                    record.values.push((None, (t, value.len())));
                    entry.values.push((None, value.to_string()));
                }
            }
        }
        records.push(record);
        entries.push(entry);
    }
    Ok(Derived {
        section: section(&records, &pool.0),
        entries,
    })
}

fn section(records: &[Record], pool: &[u8]) -> Vec<u8> {
    let count = records.len();
    let mut value_pos = 0x1c + count * 0x18;
    let str_pos = records
        .iter()
        .fold(value_pos, |p, r| p + 0x14 * r.values.len().max(1));
    let hash_pos = str_pos + ((pool.len() * 2 + 3) & !3);
    let size = hash_pos + count * 8;
    let mut out = Vec::new();
    let mut put = |v: usize| out.extend((v as u32).to_le_bytes());
    for v in [6, size, 0, count, 0x1c, hash_pos, HASH_FACTOR as usize] {
        put(v);
    }
    for r in records {
        let n = r.values.len().max(1);
        for v in [
            1,
            str_pos + r.name.0 * 2,
            r.name.1 * 2,
            r.hash_len * 2,
            value_pos,
            n,
        ] {
            put(v);
        }
        value_pos += 0x14 * n;
    }
    for r in records {
        if r.values.is_empty() {
            for _ in 0..5 {
                put(0);
            }
        }
        for (host, target) in &r.values {
            put(0);
            // spec32.c tests `name_off`, so a host at pool offset 0 counts as none.
            match host {
                Some((off, len)) if *off != 0 => {
                    put(str_pos + off * 2);
                    put(len * 2);
                }
                _ => {
                    put(0);
                    put(0);
                }
            }
            put(str_pos + target.0 * 2);
            put(target.1 * 2);
        }
    }
    for &c in pool {
        out.extend(u16::from(c).to_le_bytes());
    }
    out.resize(out.len().next_multiple_of(4), 0);
    let mut hashes: Vec<(u32, usize)> = records
        .iter()
        .enumerate()
        .map(|(i, r)| (r.hash, i))
        .collect();
    hashes.sort();
    for (h, i) in hashes {
        out.extend(h.to_le_bytes());
        out.extend((i as u32).to_le_bytes());
    }
    debug_assert_eq!(out.len(), size);
    out
}

impl Derived {
    /// `ApiSetQueryApiSetPresence` for an exact name: in the schema with a
    /// non-empty default value (`get_apiset_target` without host).
    pub fn present(&self, name: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.name.eq_ignore_ascii_case(name) && !e.values.is_empty())
    }

    /// The default target of an exact name.
    pub fn target(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
            .and_then(|e| e.values.first())
            .map(|v| v.1.as_str())
    }
}
