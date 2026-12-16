//! Parse the live RT_VERSION observations without a fixed list of fields.
use std::collections::BTreeMap;
use std::fmt::Write;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Binary(Vec<u8>),
    Text(Vec<u16>),
    Fixed { fields: [u32; 13], extra: Vec<u8> },
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Node {
    key: Vec<u16>,
    kind: u16,
    value: Value,
    children: Vec<Node>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Resource {
    bytes: Vec<u8>,
    semantic: Node,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versions(BTreeMap<(String, u16), Resource>);

fn u16_at(data: &[u8], at: usize) -> Result<u16> {
    let b = data.get(at..at + 2).ok_or("truncated WORD")?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}
fn align4(n: usize) -> Result<usize> {
    n.checked_add(3)
        .map(|n| n & !3)
        .ok_or("alignment overflow".into())
}
fn node(
    data: &[u8],
    start: usize,
    limit: usize,
    depth: usize,
    count: &mut usize,
) -> Result<(Node, usize)> {
    *count += 1;
    if depth > 16 || *count > 4096 || start.checked_add(6).ok_or("block overflow")? > limit {
        return Err("truncated or excessive version block".into());
    }
    let size = u16_at(data, start)? as usize;
    let value_len = u16_at(data, start + 2)? as usize;
    let kind = u16_at(data, start + 4)?;
    if kind > 1 {
        return Err("invalid version value type".into());
    }
    let end = start.checked_add(size).ok_or("block overflow")?;
    if size < 8 || end > limit {
        return Err("invalid version block length".into());
    }
    let mut cursor = start + 6;
    let mut key = Vec::new();
    loop {
        if cursor + 2 > end {
            return Err("unterminated version key".into());
        }
        let ch = u16_at(data, cursor)?;
        cursor += 2;
        if ch == 0 {
            break;
        }
        key.push(ch);
    }
    let value_start = align4(cursor)?;
    let value_bytes = if kind == 1 {
        value_len.checked_mul(2).ok_or("value overflow")?
    } else {
        value_len
    };
    let value_end = value_start
        .checked_add(value_bytes)
        .ok_or("value overflow")?;
    // A zero-length value need not have padding when it is the last item.
    if value_bytes != 0 && value_end > end {
        return Err("version value outside block".into());
    }
    if value_bytes == 0 && cursor > end {
        return Err("version key outside block".into());
    }
    let bytes = if value_bytes == 0 {
        &[][..]
    } else {
        &data[value_start..value_end]
    };
    let value = if kind == 1 {
        Value::Text(
            bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect(),
        )
    } else if depth == 0 && bytes.len() >= 52 && bytes[..4] == 0xfeef04bdu32.to_le_bytes() {
        let mut fields = [0; 13];
        for (index, field) in fields.iter_mut().enumerate() {
            let offset = index * 4;
            *field = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        }
        Value::Fixed {
            fields,
            extra: bytes[52..].to_vec(),
        }
    } else {
        Value::Binary(bytes.to_vec())
    };
    let mut children = Vec::new();
    let after_value = if value_bytes == 0 { cursor } else { value_end };
    let mut child = align4(after_value)?;
    while child < end {
        if end - child < 6 {
            return Err("trailing bytes after version child alignment".into());
        }
        let (parsed, next) = node(data, child, end, depth + 1, count)?;
        children.push(parsed);
        child = align4(next)?;
    }
    Ok((
        Node {
            key,
            kind,
            value,
            children,
        },
        end,
    ))
}
fn parse_version(bytes: &[u8]) -> Result<Node> {
    let (root, _) = node(bytes, 0, bytes.len(), 0, &mut 0)?;
    if root.key != "VS_VERSION_INFO".encode_utf16().collect::<Vec<_>>() {
        return Err("not a VS_VERSION_INFO root".into());
    }
    Ok(root)
}
fn hex(s: &str) -> Result<Vec<u8>> {
    if !s.len().is_multiple_of(2) || s.len() > 8 * 1024 * 1024 {
        return Err("invalid hex size".into());
    }
    s.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |b| match b {
                b'0'..=b'9' => Ok(b - b'0'),
                b'a'..=b'f' => Ok(b - b'a' + 10),
                _ => Err("noncanonical hex"),
            };
            Ok((digit(pair[0])? << 4) | digit(pair[1])?)
        })
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(str::to_string)
}
fn name_valid(name: &str) -> bool {
    let Some((prefix, value)) = name.split_at_checked(1) else {
        return false;
    };
    match prefix {
        "i" => value.len() == 4 && hex(value).is_ok(),
        "s" => value.len() <= 1024 && value.len() % 4 == 0 && hex(value).is_ok(),
        _ => false,
    }
}
/// Parse the exact `EnumResourceNamesW`/`EnumResourceLanguagesW` probe protocol.
pub fn parse_trace(trace: &str) -> Result<Versions> {
    if !trace.ends_with('\n') {
        return Err("incomplete resource trace".into());
    }
    let mut records = BTreeMap::new();
    let mut declared = None;
    for line in trace.lines() {
        if let Some(n) = line.strip_prefix("versions count=") {
            if declared.is_some() {
                return Err("duplicate version count".into());
            }
            declared = Some(n.parse::<usize>().map_err(|_| "bad version count")?);
            continue;
        }
        if declared.is_some() {
            return Err("version after count".into());
        }
        let parts: Vec<_> = line.split(' ').collect();
        if parts.len() != 5 || parts[0] != "version" {
            return Err("bad version row".into());
        }
        let id = parts[1].strip_prefix("id=").ok_or("missing id")?;
        if !name_valid(id) {
            return Err("bad version resource id".into());
        }
        let lang = parts[2].strip_prefix("lang=").ok_or("missing language")?;
        if lang.len() != 4 || hex(lang).is_err() {
            return Err("bad language".into());
        }
        let lang = u16::from_str_radix(lang, 16).map_err(|_| "bad language")?;
        let size = parts[3]
            .strip_prefix("len=")
            .ok_or("missing size")?
            .parse::<usize>()
            .map_err(|_| "bad size")?;
        let bytes = hex(parts[4].strip_prefix("data=").ok_or("missing data")?)?;
        if bytes.len() != size || size == 0 {
            return Err("resource size mismatch".into());
        }
        let semantic = parse_version(&bytes)?;
        if records
            .insert((id.to_owned(), lang), Resource { bytes, semantic })
            .is_some()
        {
            return Err("duplicate version resource".into());
        }
    }
    if declared != Some(records.len()) || records.len() > 128 {
        return Err("resource count mismatch".into());
    }
    Ok(Versions(records))
}
impl Versions {
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn describe(&self) -> String {
        fn show(out: &mut String, node: &Node, depth: usize) {
            let key = String::from_utf16_lossy(&node.key);
            let indent = "  ".repeat(depth);
            match &node.value {
                Value::Fixed { fields, extra } => {
                    let names = [
                        "signature",
                        "struct_version",
                        "file_version_ms",
                        "file_version_ls",
                        "product_version_ms",
                        "product_version_ls",
                        "flags_mask",
                        "flags",
                        "os",
                        "file_type",
                        "file_subtype",
                        "date_ms",
                        "date_ls",
                    ];
                    writeln!(out, "{indent}{key:?} type={} fixed:", node.kind).unwrap();
                    for (name, value) in names.iter().zip(fields) {
                        writeln!(out, "{indent}  {name}={value:08x}").unwrap();
                    }
                    if !extra.is_empty() {
                        writeln!(out, "{indent}  extra={extra:02x?}").unwrap();
                    }
                }
                Value::Text(words) => {
                    writeln!(
                        out,
                        "{indent}{key:?} type={} text={:?} utf16={words:04x?}",
                        node.kind,
                        String::from_utf16_lossy(words)
                    )
                    .unwrap();
                }
                Value::Binary(bytes) => {
                    writeln!(
                        out,
                        "{indent}{key:?} type={} binary={bytes:02x?}",
                        node.kind
                    )
                    .unwrap();
                    if key == "Translation" && bytes.len() % 4 == 0 {
                        for p in bytes.as_chunks::<4>().0 {
                            writeln!(
                                out,
                                "{indent}  language={:04x} codepage={:04x}",
                                u16::from_le_bytes([p[0], p[1]]),
                                u16::from_le_bytes([p[2], p[3]])
                            )
                            .unwrap();
                        }
                    }
                }
            }
            for child in &node.children {
                show(out, child, depth + 1);
            }
        }
        let mut result = String::new();
        writeln!(result, "version resources={}", self.count()).unwrap();
        for ((id, lang), resource) in &self.0 {
            writeln!(
                result,
                "id={id} language={lang:04x} bytes={}",
                resource.bytes.len()
            )
            .unwrap();
            show(&mut result, &resource.semantic, 0);
        }
        result
    }
}
/// A missing builtin reference cannot establish parity, even if both are absent.
pub fn compare(builtin: &Versions, candidate: &Versions) -> Result<()> {
    if builtin.0.is_empty() {
        return Err("installed Wine has no RT_VERSION reference".into());
    }
    if !builtin.0.keys().eq(candidate.0.keys()) {
        return Err(format!(
            "version resource name/language mismatch: builtin={:?} candidate={:?}",
            builtin.0.keys(),
            candidate.0.keys()
        ));
    }
    let mut errors = Vec::new();
    for (key, reference) in &builtin.0 {
        let actual = &candidate.0[key];
        if reference.semantic != actual.semantic {
            errors.push(format!("version semantic mismatch: {key:?}"));
        }
        if reference.bytes != actual.bytes {
            errors.push(format!("version resource bytes mismatch: {key:?}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0; 6];
        for c in key.encode_utf16().chain([0]) {
            b.extend_from_slice(&c.to_le_bytes());
        }
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        b.extend_from_slice(value);
        for child in children {
            while !b.len().is_multiple_of(4) {
                b.push(0);
            }
            b.extend_from_slice(child);
        }
        let size = b.len() as u16;
        b[..2].copy_from_slice(&size.to_le_bytes());
        let len = if kind == 1 {
            value.len() / 2
        } else {
            value.len()
        } as u16;
        b[2..4].copy_from_slice(&len.to_le_bytes());
        b[4..6].copy_from_slice(&kind.to_le_bytes());
        b
    }
    fn trace(bytes: &[u8]) -> String {
        let mut line = format!("version id=i0001 lang=0409 len={} data=", bytes.len());
        for b in bytes {
            write!(line, "{b:02x}").unwrap();
        }
        format!("{line}\nversions count=1\n")
    }
    #[test]
    fn parses_dynamic_unknown_fields_and_detects_missing_or_changed_resources() {
        let child = block("UnexpectedField", 1, &[65, 0, 0, 0], &[]);
        let root = block("VS_VERSION_INFO", 0, &[], &[child]);
        let reference = parse_trace(&trace(&root)).unwrap();
        assert!(reference.describe().contains("UnexpectedField"));
        compare(&reference, &reference).unwrap();
        let absent = parse_trace("versions count=0\n").unwrap();
        assert!(compare(&reference, &absent).is_err());
        assert!(compare(&absent, &absent).is_err());
        let changed = parse_trace(&trace(&root).replace("41000000", "42000000")).unwrap();
        let differences = compare(&reference, &changed).unwrap_err();
        assert!(differences.contains("semantic"));
        assert!(differences.contains("bytes mismatch"));
        assert!(parse_trace(&trace(&root).replace("len=", "len=999")).is_err());
        assert!(parse_trace("versions count=1\n").is_err());
    }
    #[test]
    fn fixed_fields_translations_and_resource_ids_are_not_assumed() {
        let mut fixed = [0u8; 52];
        fixed[..4].copy_from_slice(&0xfeef04bdu32.to_le_bytes());
        fixed[8..12].copy_from_slice(&0x12345678u32.to_le_bytes());
        let translation = block("Translation", 0, &[9, 4, 0xb0, 4, 17, 4, 0xe4, 4], &[]);
        let root = block("VS_VERSION_INFO", 0, &fixed, &[translation]);
        let one = trace(&root);
        let parsed = parse_trace(&one).unwrap();
        let description = parsed.describe();
        assert!(description.contains("file_version_ms=12345678"));
        assert!(description.contains("language=0409 codepage=04b0"));
        assert!(description.contains("language=0411 codepage=04e4"));
        let other = parse_trace(&one.replace("lang=0409", "lang=0411")).unwrap();
        assert!(compare(&parsed, &other)
            .unwrap_err()
            .contains("name/language"));
        let first = one.lines().next().unwrap();
        let second = first.replace("id=i0001", "id=s0041");
        let multiple = parse_trace(&format!("{second}\n{first}\nversions count=2\n")).unwrap();
        assert_eq!(multiple.count(), 2);
        assert!(parse_trace(&format!("{first}\n{first}\nversions count=2\n")).is_err());
        let mut truncated = root.clone();
        truncated[0..2].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(parse_trace(&trace(&truncated)).is_err());
    }
    #[test]
    fn raw_padding_is_compared_even_when_semantics_match() {
        let child = block("A", 1, &[65, 0, 0, 0], &[]);
        let root = block("VS_VERSION_INFO", 0, &[], &[child]);
        let mut different = root.clone();
        // Root key ends at offset 38; offsets 38..40 are alignment padding.
        different[38] = 0x7f;
        let a = parse_trace(&trace(&root)).unwrap();
        let b = parse_trace(&trace(&different)).unwrap();
        assert_eq!(
            a.0.values().next().unwrap().semantic,
            b.0.values().next().unwrap().semantic
        );
        assert!(compare(&a, &b).unwrap_err().contains("bytes mismatch"));
    }
}
