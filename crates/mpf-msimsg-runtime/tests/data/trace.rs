use super::*;
use std::fmt::Write;

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
pub fn identity(target: Target, ordinary: bool) -> String {
    let (machine, magic) = target.headers();
    format!("identity machine={machine:04x} magic={magic:04x} dll=1 subsystem=3 tag={} path={} error={}\n", if ordinary { 0 } else { 1 }, u8::from(ordinary), if ordinary { 0 } else { 126 })
}
fn handle(s: &mut String, target: Target, ordinary: bool, phase: &str) {
    s.push_str(&identity(target, ordinary));
    writeln!(
        s,
        "handle phase={phase} len=268 data={}",
        hex(&pe::payload())
    )
    .unwrap();
}
pub fn load_mode(target: Target, ordinary: bool) -> String {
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
    format!("load mode=ordinary success=0 error=126\nload-retry mode=ordinary success=0 error=126\n{}complete\n", load_mode(target, false))
}
pub fn substituted(target: Target, ordinary: bool, stage: &str) -> Result<String> {
    let mode = if ordinary { "ordinary" } else { "datafile" };
    let error = if ordinary { 324508639 } else { 0 };
    let line = match stage {
        // Wrong absolute path, therefore a distinct ordinary module too.
        "repeat" => format!("repeat mode={mode} success=1 same=0 error={error}\n"),
        "reload" => format!("reload mode={mode} success=1 error={error}\n"),
        _ => return Err("unknown substitution stage".into()),
    };
    let s = load_mode(target, ordinary);
    let needle = if stage == "repeat" {
        format!(
            "repeat mode={mode} success=1 same={} error={error}\n",
            u8::from(ordinary)
        )
    } else {
        line.clone()
    };
    let start = s.find(&needle).ok_or("missing expected stage")?;
    Ok(format!(
        "{}{line}{}",
        &s[..start],
        if ordinary {
            identity(target, true)
        } else {
            String::new()
        }
    ))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Positive,
    Altered,
    Absent,
}
fn version_api(s: &mut String, missing: bool) {
    for api in ["W", "A", "Ex0", "Ex1", "Ex2"] {
        // Wine version APIs report DATA_NOT_FOUND, unlike direct RT_VERSION lookup.
        let error = if missing { 2 } else { 1812 };
        writeln!(s, "version-size api={api} size=0 handle=0 error={error}\nversion-info api={api} success=0 error={error}").unwrap();
    }
}
pub fn resource_row(kind: Kind, language: u16) -> String {
    let mut b = pe::payload();
    if kind == Kind::Altered {
        b[0] = b'X';
    }
    format!(
        "resource type=i000a id=i06a7 lang={language:04x} len=268 data={}\n",
        hex(&b)
    )
}
fn resource_api(s: &mut String) {
    for label in [
        "find-W",
        "find-A",
        "find-ex-neutral",
        "find-ex-W",
        "find-ex-A",
    ] {
        writeln!(s, "resource-api {label} success=1 same=1 error=324508639").unwrap();
    }
    s.push_str("resource-api size value=268 error=324508639\nresource-api load success=1 error=324508639\nresource-api lock success=1 error=324508639\nresource-api missing-type success=0 same=0 error=1813\nresource-api missing-name success=0 same=0 error=1814\nresource-api missing-language success=0 same=0 error=1815\nresource-api absent-version success=0 same=0 error=1813\nresource-api enum-missing-type success=0 calls=0 error=1813\nresource-api enum-missing-name success=0 calls=0 error=1814\nresource-api free success=0 error=324508639\n");
}
pub fn resources(target: Target, kind: Kind, ordinary: bool) -> String {
    let mut s = identity(target, ordinary);
    if kind == Kind::Absent {
        s.push_str("inventory success=0 types=0 names=0 leaves=0 error=1812\n");
    } else {
        s.push_str(&resource_row(kind, 0x0409));
        s.push_str("inventory success=1 types=1 names=1 leaves=1 error=324508639\n");
        resource_api(&mut s);
    }
    version_api(&mut s, false);
    s.push_str("complete\n");
    s
}
pub fn language_control(target: Target) -> String {
    format!("{}language known success=1 error=324508639\n{}language missing-W success=0 error=1815\nlanguage missing-A success=0 error=1815\ncomplete\n", identity(target, false), resource_row(Kind::Positive, 0x0410))
}
pub fn missing() -> String {
    let mut s = "missing ordinary=0 error=126\nmissing datafile=0 error=2\n".to_string();
    version_api(&mut s, true);
    s.push_str("complete\n");
    s
}
pub fn stderr(path: &str, mode: &str) -> Result<String> {
    Ok(match mode {
        "--load" | "--load-native-reference" => format!(
            "{}{}",
            format!("loaded module: {path}\n").repeat(4),
            format!("datafile source: {path}\n").repeat(4)
        ),
        "--load-reject-builtin" => format!("datafile source: {path}\n").repeat(4),
        "--resources-ordinary" => format!("loaded module: {path}\n"),
        "--resources" | "--language-control" => format!("datafile source: {path}\n"),
        "--missing" => String::new(),
        _ => return Err(format!("unknown probe mode {mode}")),
    })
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
