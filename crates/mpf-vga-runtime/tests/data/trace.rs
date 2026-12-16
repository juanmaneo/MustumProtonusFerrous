use super::*;
use std::fmt::Write;

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
pub fn identity(target: Target) -> String {
    let (machine, magic) = target.headers();
    format!(
        "identity machine={machine:04x} magic={magic:04x} dll=0 subsystem=1 tag=1 path=0 error=126\n"
    )
}
pub fn ordinary_identity(target: Target) -> String {
    identity(target).replace("tag=1 path=0 error=126", "tag=0 path=1 error=0")
}
fn handle(s: &mut String, target: Target, ordinary: bool, phase: &str) {
    s.push_str(&if ordinary {
        ordinary_identity(target)
    } else {
        identity(target)
    });
    writeln!(
        s,
        "handle phase={phase} len=868 data={}",
        hex(&pe::expected_version())
    )
    .unwrap();
}
fn load_mode(target: Target, ordinary: bool) -> String {
    let mode = if ordinary { "ordinary" } else { "datafile" };
    let error = if ordinary { 324508639 } else { 0 };
    let mut s = format!("load mode={mode} success=1 error={error}\n");
    handle(&mut s, target, ordinary, "first");
    for i in 0..9 {
        writeln!(
            s,
            "export index={i} present=0 error={}",
            if ordinary { 127 } else { 126 }
        )
        .unwrap();
    }
    writeln!(
        s,
        "repeat mode={mode} success=1 same={} error={error}",
        u8::from(ordinary)
    )
    .unwrap();
    handle(&mut s, target, ordinary, "repeat");
    writeln!(s, "free-repeat mode={mode} success=1 error=324508639").unwrap();
    handle(&mut s, target, ordinary, "retained");
    writeln!(s, "free-final mode={mode} success=1 error=324508639\nafter-free mode={mode} registered=0 error=126\nreload mode={mode} success=1 error={error}").unwrap();
    handle(&mut s, target, ordinary, "reload");
    writeln!(s, "free-reload mode={mode} success=1 error=324508639").unwrap();
    s
}
pub fn loads(target: Target) -> String {
    format!(
        "{}{}complete\n",
        load_mode(target, true),
        load_mode(target, false)
    )
}
pub fn reject_builtin(target: Target) -> String {
    format!(
        "load mode=ordinary success=0 error=126\nload-retry mode=ordinary success=0 error=126\n{}complete\n",
        load_mode(target, false)
    )
}
pub fn substituted(target: Target, stage: &str) -> Result<String> {
    let line = match stage {
        "repeat" => "repeat mode=datafile success=1 same=0 error=0\n",
        "reload" => "reload mode=datafile success=1 error=0\n",
        _ => return Err("unknown substitution stage".into()),
    };
    let s = load_mode(target, false);
    let end = s.find(line).ok_or("missing expected stage")? + line.len();
    Ok(s[..end].to_string())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Positive,
    Altered,
    Absent,
}
pub fn version_bytes(kind: Kind) -> Vec<u8> {
    if kind == Kind::Absent {
        return Vec::new();
    }
    let mut b = pe::expected_version();
    if kind == Kind::Altered {
        let needle = pe::utf16("Wine vga");
        let pos = b.windows(needle.len()).position(|w| w == needle).unwrap();
        b[pos] = b'X';
    }
    b
}
pub fn version_rows(kind: Kind) -> String {
    if kind == Kind::Absent {
        return "versions count=0\n".into();
    }
    format!(
        "version id=i0001 lang=0000 len=868 data={}\nversions count=1\n",
        hex(&version_bytes(kind))
    )
}
fn api(s: &mut String, kind: Kind, missing: bool) {
    for api in ["W", "A", "Ex0", "Ex1", "Ex2"] {
        if kind == Kind::Absent {
            writeln!(
                s,
                "version-size api={api} size=0 handle=0 error={}",
                if missing { 2 } else { 1812 }
            )
            .unwrap();
            continue;
        }
        writeln!(s, "version-size api={api} size=1740 handle=0 error=0").unwrap();
        writeln!(s, "version-info api={api} success=1 error=0").unwrap();
        let fixed = pe::FIXED
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        writeln!(
            s,
            "query api={api} key=root success=1 len=52 error=324508639 data={}",
            hex(&fixed)
        )
        .unwrap();
        writeln!(
            s,
            "query api={api} key=Translation success=1 len=4 error=324508639 data=0904b004"
        )
        .unwrap();
        for (key, value) in pe::STRINGS {
            let value = if kind == Kind::Altered && key == "FileDescription" {
                "Xine vga"
            } else {
                value
            };
            writeln!(
                s,
                "query api={api} key={key} encoding=W success=1 len={} error=324508639 data={}",
                value.len() + 1,
                hex(&pe::utf16(value))
            )
            .unwrap();
            let mut bytes = value.as_bytes().to_vec();
            bytes.push(0);
            writeln!(
                s,
                "query api={api} key={key} encoding=A success=1 len={} error=324508639 data={}",
                bytes.len(),
                hex(&bytes)
            )
            .unwrap();
        }
        for encoding in ["W", "A"] {
            writeln!(s, "query api={api} key=NoSuchField encoding={encoding} success=0 len=0 error=1813 data=").unwrap();
        }
    }
}
pub fn resources(target: Target, kind: Kind) -> String {
    let mut s = identity(target);
    if kind == Kind::Absent {
        s.push_str("inventory success=0 types=0 names=0 leaves=0 error=1812\nversions count=0\n");
    } else {
        s.push_str("resource type=i0010 id=i0001 lang=0000 len=868\n");
        s.push_str(version_rows(kind).lines().next().unwrap());
        s.push('\n');
        s.push_str(
            "inventory success=1 types=1 names=1 leaves=1 error=324508639\nversions count=1\n",
        );
    }
    if kind != Kind::Absent {
        s.push_str(&resource_api());
    }
    api(&mut s, kind, false);
    s.push_str("complete\n");
    s
}
fn resource_api() -> String {
    let mut s = String::new();
    for label in ["find-W", "find-A", "find-ex-neutral"] {
        writeln!(s, "resource-api {label} success=1 same=1 error=324508639").unwrap();
    }
    s.push_str("resource-api size value=868 error=324508639\nresource-api load success=1 error=324508639\nresource-api lock success=1 error=324508639\nresource-api missing-type success=0 same=0 error=1813\nresource-api missing-name success=0 same=0 error=1814\nresource-api missing-language success=1 same=1 error=324508639\nresource-api enum-missing-type success=0 calls=0 error=1813\nresource-api enum-missing-name success=0 calls=0 error=1814\nresource-api free success=0 error=324508639\n");
    s
}
pub fn language_control(target: Target) -> String {
    format!(
        "{}language known success=1 error=324508639\n{}language missing-W success=0 error=1815\nlanguage missing-A success=0 error=1815\ncomplete\n",
        identity(target),
        version_rows(Kind::Positive).replace("lang=0000", "lang=0410")
    )
}
pub fn ordinary_resources(target: Target) -> String {
    resources(target, Kind::Positive).replacen(&identity(target), &ordinary_identity(target), 1)
}
pub fn missing() -> String {
    let mut s = "missing ordinary=0 error=126\nmissing datafile=0 error=2\n".to_string();
    api(&mut s, Kind::Absent, true);
    s.push_str("complete\n");
    s
}
pub fn versions(s: &str) -> Result<version_resource::Versions> {
    let rows = s
        .lines()
        .filter(|line| line.starts_with("version ") || line.starts_with("versions "))
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    version_resource::parse_trace(&rows)
}
pub fn difference(expected: &str, actual: &str) -> String {
    let a = expected.split_inclusive('\n').collect::<Vec<_>>();
    let b = actual.split_inclusive('\n').collect::<Vec<_>>();
    let mut diff = String::new();
    for i in 0..a.len().max(b.len()) {
        if a.get(i) != b.get(i) {
            writeln!(
                diff,
                "line {} expected={:?} actual={:?}",
                i + 1,
                a.get(i),
                b.get(i)
            )
            .unwrap();
        }
    }
    diff
}
pub fn exact(expected: &str, actual: &str) -> Result<()> {
    let diff = difference(expected, actual);
    if diff.is_empty() {
        Ok(())
    } else {
        Err(diff)
    }
}
pub fn stderr(actual: &str, path: &str, mode: &str) -> Result<()> {
    let expected = match mode {
        "--load" | "--load-native-reference" => {
            format!(
                "{}{}",
                format!("loaded module: {path}\n").repeat(4),
                format!("datafile source: {path}\n").repeat(4)
            )
        }
        "--resources-ordinary" => format!("loaded module: {path}\n"),
        "--resources" | "--language-control" => format!("datafile source: {path}\n"),
        "--load-reject-builtin" => format!("datafile source: {path}\n").repeat(4),
        "--missing" => String::new(),
        _ => return Err(format!("unknown probe mode {mode}")),
    };
    exact(&expected, actual)
}
pub fn validate(work: &Path, label: &str, expected: &str, actual: &str) -> Result<()> {
    write_new(&work.join(format!("{label}-expected.trace")), expected)?;
    let diff = difference(expected, actual);
    write_new(&work.join(format!("{label}.diff")), &diff)?;
    if diff.is_empty() {
        Ok(())
    } else {
        Err(format!("{label} trace mismatch:\n{diff}"))
    }
}
