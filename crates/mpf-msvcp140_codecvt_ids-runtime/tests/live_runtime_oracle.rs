//! Independent, opt-in Wine 11.22 msvcp140_codecvt_ids oracle. Never imports
//! the portable model. Builtin (`=b`) and freshly built native (`=n`) images
//! must produce the same exact trace, which must also equal the trace derived
//! here from the pinned source contract.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
// Shared hardened sandbox; VGA-specific defaults (`fresh`, `Session::new`) are unused here.
#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;

const MODULE: &str = "msvcp140_codecvt_ids";
const EVIDENCE: &str = "msvcp140_codecvt_ids-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 5] = [
    (
        "dlls/msvcp140_codecvt_ids/Makefile.in",
        "3d97909b489ad0b9f8dd2995d83c8b8b18cb2ff58f86902f054bc009661d3226",
    ),
    (
        "dlls/msvcp140_codecvt_ids/main.c",
        "9b91a0cd2a23c5de6f18c3254159e2ee373c89104010434014dd48c3745cd8e7",
    ),
    (
        "dlls/msvcp140_codecvt_ids/msvcp140_codecvt_ids.spec",
        "0ced31178655429f4da6149985f7d20cff024ce375911345d08cc9a1f7417e3d",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
    (
        "libs/winecrt0/crt_dllmain.c",
        "3de7afca3674f57ccbc0f9307c0ea4df9ce9084bb5fbbcf41d3a5b1c6bf9c406",
    ),
];
const NAMES: [&str; 4] = [
    "?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_S_QU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_UDU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_U_QU_Mbstatet@@@std@@2V0locale@2@A",
];
const ENTRY_REASONS: [u32; 6] = [0, 1, 2, 3, 4, u32::MAX];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(value: Option<&OsStr>) -> Result<Self> {
        match value.map(|v| v.to_str()) {
            None | Some(Some("x86_64-pc-windows-gnu")) => Ok(Self::X64),
            Some(Some("i686-pc-windows-gnu")) => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_MSVCP140_CODECVT_IDS_RUNTIME_TARGET").as_deref())
    }
    fn triple(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-gnu",
            Self::X86 => "i686-pc-windows-gnu",
        }
    }
    fn gcc(self) -> &'static str {
        match self {
            Self::X64 => "/usr/bin/x86_64-w64-mingw32-gcc",
            Self::X86 => "/usr/bin/i686-w64-mingw32-gcc",
        }
    }
    fn objdump(self) -> &'static str {
        match self {
            Self::X64 => "/usr/bin/x86_64-w64-mingw32-objdump",
            Self::X86 => "/usr/bin/i686-w64-mingw32-objdump",
        }
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/msvcp140_codecvt_ids.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/msvcp140_codecvt_ids.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/msvcp140_codecvt_ids.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/msvcp140_codecvt_ids.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\msvcp140_codecvt_ids.dll",
            Self::X86 => "C:\\windows\\syswow64\\msvcp140_codecvt_ids.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/msvcp140_codecvt_ids-runtime/msvcp140_codecvt_ids.dll",
            Self::X86 => "target/msvcp140_codecvt_ids-runtime/i686/msvcp140_codecvt_ids.dll",
        }
    }
    fn width(self) -> usize {
        match self {
            Self::X64 => 8,
            Self::X86 => 4,
        }
    }
    fn pattern(self, i: u64) -> u64 {
        match self {
            Self::X64 => 0x0123_4567_89ab_cdef ^ ((i + 1) << 60) ^ (i + 1),
            Self::X86 => 0x89ab_cdef ^ ((i + 1) << 28) ^ (i + 1),
        }
    }
}

fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}
fn text(p: &Path) -> Result<String> {
    fs::read_to_string(p)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| format!("{}: {e}", p.display()))
}
fn exact(expected: &str, actual: &str) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "trace mismatch at line {}: expected {:?}, actual {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    ))
}
fn windows_path(p: &Path) -> Result<String> {
    let s = p.to_str().ok_or("non UTF-8 path")?;
    if !p.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
        || s.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {s:?}"));
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}

/// The main trace derived from main.c, the spec and winecrt0's DllMain.
fn expected_main(target: Target) -> String {
    let (machine, characteristics) = match target {
        Target::X64 => ("8664", "2026"),
        Target::X86 => ("014c", "2106"),
    };
    let dll_characteristics = match target {
        Target::X64 => "0160",
        Target::X86 => "0140",
    };
    let values = |label: &str, f: &dyn Fn(u64) -> u64| {
        let v: Vec<String> = (0..4).map(|i| format!("{:x}", f(i))).collect();
        format!("values {label} {}\n", v.join(" "))
    };
    let mut s = format!(
        "header machine={machine} characteristics={characteristics} subsystem=3 subsystem-version=6.0 os-version=4.0 dll-characteristics={dll_characteristics} entry=1\n\
         directories resource=0 tls=0\n\
         import kernel32.dll!DisableThreadLibraryCalls resolved=1\n\
         imports dlls=1\n\
         exports base=1 functions=4 names=4 name=msvcp140_codecvt_ids.dll\n"
    );
    for (i, name) in NAMES.iter().enumerate() {
        s.push_str(&format!(
            "export {} {name} section=.bss chars=c0000080 protect=00000008\n",
            i + 1
        ));
    }
    s.push_str(&format!(
        "objects width={} disjoint=1 aligned=1 absent=16\n\
         ldr attach entry-matches=1 no-dll-calls=1 process-attached=1 image-dll=1\n",
        target.width()
    ));
    s.push_str(&values("initial", &|_| 0));
    s.push_str(&values("written", &|i| target.pattern(i)));
    s.push_str(
        "repeat same-handle-and-storage=1\n\
         thread same-module-and-values=1 write-visible=1\n\
         ldr after-thread entry-matches=1 no-dll-calls=1 process-attached=1 image-dll=1\n\
         unload gone=1\n\
         ldr reload entry-matches=1 no-dll-calls=1 process-attached=1 image-dll=1\n",
    );
    s.push_str(&values("reloaded", &|_| 0));
    s.push_str(&values("rewritten", &|i| target.pattern(3 - i)));
    s.push_str("final gone=1\n");
    s
}

/// Entry rows are architecture independent: x86 measures the callee's stack
/// pop, and a correct WINAPI entry leaves a zero residual (cdecl would leave 12;
/// the probe's built-in negative control checks exactly that).
fn expected_entry() -> String {
    let mut s = String::new();
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                let calls = u32::from(reason == 1);
                s.push_str(&format!(
                    "entry reason={reason:08x} hook={hook} reserved={reserved} result=1 calls={calls} module=1 stack=0 storage-untouched=1 restored=1\n"
                ));
            }
        }
    }
    s
}

fn source_audit(root: &Path, work: &Path) -> Result<()> {
    let cache = root.join("target/wine");
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let p = cache.join(name);
        fs::metadata(&p).map_err(|e| {
            format!(
                "missing pinned source {}: {e}; fetch individually at Wine 11.22 commit {PIN}",
                p.display()
            )
        })?;
        let label = format!("source-{i}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&p),
            work,
            &label,
        )?;
        exact(
            &format!("{hash}  {}\n", p.display()),
            &text(&work.join(format!("{label}.stdout")))?,
        )
        .map_err(|e| format!("source {name} differs from Wine 11.22 commit {PIN}: {e}"))?;
    }
    let spec: String = NAMES
        .iter()
        .zip([
            "codecvt_char16_id",
            "codecvt_char16_char8_id",
            "codecvt_char32_id",
            "codecvt_char32_char8_id",
        ])
        .map(|(name, symbol)| format!("@ extern {name} {symbol}\n"))
        .collect();
    exact(
        &spec,
        &text(&cache.join("dlls/msvcp140_codecvt_ids/msvcp140_codecvt_ids.spec"))?,
    )?;
    exact(
        "MODULE = msvcp140_codecvt_ids.dll\n\nSOURCES = \\\n\tmain.c\n",
        &text(&cache.join("dlls/msvcp140_codecvt_ids/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))
}

fn marker(image: &[u8], builtin: bool) -> Result<()> {
    if image.windows(16).any(|w| w == b"Wine builtin DLL") == builtin {
        Ok(())
    } else {
        Err(format!("builtin marker presence must be {builtin}"))
    }
}

fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("{MODULE} {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    source_audit(root, &work)?;
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join(
                "crates/mpf-msvcp140_codecvt_ids-runtime/tests/data/codecvt-ids-runtime-oracle.c",
            ))
            .arg("-o")
            .arg(work.join("probe.exe")),
        &work,
        "compile",
    )?;
    checked(
        bounded(root, &work, OsStr::new(target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    let imports: Vec<String> = text(&work.join("probe-pe.stdout"))?
        .lines()
        .filter_map(|l| l.trim().strip_prefix("DLL Name: "))
        .map(str::to_ascii_lowercase)
        .collect();
    if imports.iter().any(|n| n.contains(MODULE)) || !imports.iter().any(|n| n == "kernel32.dll") {
        return Err("probe must not import the module under test".into());
    }
    Ok(work)
}

fn probe(
    s: &Session<'_>,
    artifacts: &Path,
    args: &[String],
    path: &str,
    label: &str,
) -> Result<String> {
    checked(
        s.command("/usr/bin/wine", "45s")
            .arg(artifacts.join("probe.exe"))
            .args(args),
        &s.work,
        label,
    )?;
    let stderr = text(&s.work.join(format!("{label}.stderr")))?;
    for line in stderr.lines() {
        let loaded = line
            .strip_prefix("loaded module: ")
            .ok_or_else(|| format!("{label}: unexpected stderr {line:?}"))?;
        if !loaded.eq_ignore_ascii_case(path) {
            return Err(format!("{label}: loaded {loaded:?}, expected {path:?}"));
        }
    }
    if stderr.is_empty() {
        return Err(format!("{label}: no loaded module reported"));
    }
    text(&s.work.join(format!("{label}.stdout")))
}

/// Runs both probe modes; returns (main traces, entry trace).
fn run_traces(
    s: &Session<'_>,
    artifacts: &Path,
    path: &str,
    prefix: &str,
) -> Result<(Vec<String>, String)> {
    let mut main = Vec::new();
    for i in 0..2 {
        main.push(probe(
            s,
            artifacts,
            &["--main".into(), path.into()],
            path,
            &format!("{prefix}main-{i}"),
        )?);
    }
    let mut entry = String::new();
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                entry.push_str(&probe(
                    s,
                    artifacts,
                    &[
                        "--entry".into(),
                        path.into(),
                        format!("{reason:08x}"),
                        hook.to_string(),
                        reserved.to_string(),
                    ],
                    path,
                    &format!("{prefix}entry-{reason:08x}-{hook}-{reserved}"),
                )?);
            }
        }
    }
    Ok((main, entry))
}

fn verify(target: Target, (main, entry): &(Vec<String>, String)) -> Result<()> {
    for trace in main {
        exact(&expected_main(target), trace)?;
    }
    exact(&expected_entry(), entry)
}

/// Rename the first export in the name table: the probe must reject it.
fn altered_export(image: &[u8]) -> Result<Vec<u8>> {
    let needle = NAMES[0].as_bytes();
    let at = image
        .windows(needle.len() + 1)
        .position(|w| &w[..needle.len()] == needle && w[needle.len()] == 0)
        .ok_or("export name not found")?;
    let mut altered = image.to_vec();
    altered[at + needle.len() - 1] = b'B';
    Ok(altered)
}

fn lane(
    root: &Path,
    artifacts: &Path,
    target: Target,
    candidate: Option<&[u8]>,
) -> Result<(Vec<String>, String)> {
    let work = artifacts.join(if candidate.is_some() {
        "candidate"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, MODULE);
    s.native = candidate.is_some();
    let result = (|| -> Result<(Vec<String>, String)> {
        checked(
            s.command("/usr/bin/wine", "10s").arg("--version"),
            &s.work,
            "wine-version",
        )?;
        exact("wine-11.22\n", &text(&s.work.join("wine-version.stdout"))?)?;
        checked(
            s.command("/usr/bin/wine", "100s")
                .env("WINEDLLOVERRIDES", format!("{MODULE}=b"))
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let prefix = fs::read(s.work.join(target.prefix_file())).map_err(|e| e.to_string())?;
        marker(&prefix, true)?;
        if prefix != fs::read(target.installed()).map_err(|e| e.to_string())? {
            return Err("prefix builtin differs from installed bytes".into());
        }
        write_new(
            &s.work.join("builtin-image-proof.txt"),
            format!(
                "byte-identical to {}\nbuiltin marker present\n",
                target.installed()
            ),
        )?;
        let path = match candidate {
            Some(image) => {
                marker(image, false)?;
                let p = s.work.join("msvcp140_codecvt_ids.dll");
                write_new(&p, image)?;
                windows_path(&p)?
            }
            None => target.builtin().into(),
        };
        let traces = run_traces(&s, artifacts, &path, "")?;
        verify(target, &traces)?;
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => {
                // Independent native baseline: the builtin bytes, unmarked, loaded as =n.
                let mut unmarked = prefix.clone();
                let at = unmarked
                    .windows(16)
                    .position(|w| w == b"Wine builtin DLL")
                    .ok_or("missing builtin marker")?;
                unmarked[at..at + 16].fill(0);
                marker(&unmarked, false)?;
                fs::create_dir(s.work.join("native-reference")).map_err(|e| e.to_string())?;
                let p = s.work.join("native-reference/msvcp140_codecvt_ids.dll");
                write_new(&p, &unmarked)?;
                let native = windows_path(&p)?;
                let mut command = s.command("/usr/bin/wine", "45s");
                command.env("WINEDLLOVERRIDES", format!("{MODULE}=n"));
                checked(
                    command
                        .arg(artifacts.join("probe.exe"))
                        .args(["--main", &native]),
                    &s.work,
                    "native-reference-main",
                )?;
                exact(
                    &expected_main(target),
                    &text(&s.work.join("native-reference-main.stdout"))?,
                )?;
                unmarked
            }
        };
        // Negative controls: an altered export table and a missing native file must fail.
        fs::create_dir(s.work.join("altered")).map_err(|e| e.to_string())?;
        let altered = s.work.join("altered/msvcp140_codecvt_ids.dll");
        write_new(&altered, altered_export(&reference)?)?;
        for (label, path) in [
            ("altered-export", windows_path(&altered)?),
            (
                "missing-native",
                windows_path(&s.work.join("missing/msvcp140_codecvt_ids.dll"))?,
            ),
        ] {
            let mut command = s.command("/usr/bin/wine", "45s");
            command.env("WINEDLLOVERRIDES", format!("{MODULE}=n"));
            let status = sandbox::logged(
                command
                    .arg(artifacts.join("probe.exe"))
                    .args(["--main", &path]),
                &s.work,
                label,
            )?;
            if status.code() != Some(90) {
                return Err(format!(
                    "{label}: expected deliberate rejection 90, got {status}"
                ));
            }
            let stderr = text(&s.work.join(format!("{label}.stderr")))?;
            let reason = if label == "missing-native" {
                "probe failure: load/path"
            } else {
                "probe failure: export name/ordinal order"
            };
            if !stderr.lines().any(|l| l.starts_with(reason)) {
                return Err(format!("{label}: missing {reason:?} in {stderr:?}"));
            }
        }
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2 main traces and {} entry rows equal the source-derived trace; altered/missing controls rejected\n",
                target.triple(),
                expected_entry().lines().count()
            ),
        )?;
        Ok(traces)
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(t), Ok(())) => Ok(t),
        (a, b) => Err(format!(
            "lane={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}

fn installed_cargo() -> Result<PathBuf> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO")
            .ok_or("set MPF_CARGO to a direct installed stable cargo, not a rustup shim")?,
    );
    let real = cargo
        .canonicalize()
        .map_err(|e| format!("MPF_CARGO: {e}"))?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO must be a direct installed cargo, not a rustup shim".into());
    }
    Ok(real)
}

fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = installed_cargo()?;
    let bin = cargo.parent().ok_or("cargo parent")?;
    let output = root.join(target.candidate());
    match fs::symlink_metadata(&output) {
        Ok(meta) if meta.file_type().is_file() => {
            fs::rename(&output, work.join("pre-build-msvcp140_codecvt_ids.dll"))
                .map_err(|e| e.to_string())?;
        }
        Ok(_) => return Err("candidate is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    let mut c = sandbox::bounded_build(root, work, cargo.as_os_str(), "600s");
    c.env(
        "PATH",
        env::join_paths([bin, Path::new("/usr/bin"), Path::new("/bin")])
            .map_err(|e| e.to_string())?,
    )
    .env("RUSTC", bin.join("rustc"))
    .args([
        "run",
        "--locked",
        "--offline",
        "--package",
        "xtask",
        "--",
        "msvcp140_codecvt_ids-dll",
        "--target",
        target.triple(),
    ]);
    if target == Target::X86 {
        c.arg("--build-std");
    }
    checked(&mut c, work, "build-candidate")?;
    let meta = fs::symlink_metadata(&output)
        .map_err(|e| format!("builder produced no fresh {}: {e}", output.display()))?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("fresh output is not an in-target regular file".into());
    }
    let image = fs::read(&output).map_err(|e| e.to_string())?;
    marker(&image, false)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}

fn opt_in() -> Result<()> {
    if env::var_os("MPF_MSVCP140_CODECVT_IDS_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_MSVCP140_CODECVT_IDS_RUNTIME_LIVE=1".into())
    }
}

#[test]
fn expected_traces_follow_the_source_contract() {
    for target in [Target::X64, Target::X86] {
        let main = expected_main(target);
        assert_eq!(main.lines().count(), 21);
        assert_eq!(main.matches("values initial 0 0 0 0\n").count(), 1);
        assert_eq!(main.matches("values reloaded 0 0 0 0\n").count(), 1);
        for name in NAMES {
            assert_eq!(main.matches(name).count(), 1);
        }
        let entry = expected_entry();
        assert_eq!(entry.lines().count(), 24);
        assert_eq!(entry.matches("calls=1").count(), 4);
        assert_eq!(entry.matches("reason=00000001").count(), 4);
        assert!(exact(&main, &main.replacen("gone=1", "gone=0", 1)).is_err());
    }
    assert!(expected_main(Target::X64).contains("width=8"));
    assert!(expected_main(Target::X86).contains("width=4"));
    assert_eq!(expected_entry().matches("stack=0 ").count(), 24);
    assert_eq!(
        Target::parse(Some(OsStr::new("i686-pc-windows-gnu"))),
        Ok(Target::X86)
    );
    assert_eq!(Target::parse(None), Ok(Target::X64));
    assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
}

#[test]
fn altered_export_control_changes_only_the_first_name() {
    let mut image = b"xx".to_vec();
    image.extend_from_slice(NAMES[0].as_bytes());
    image.push(0);
    let altered = altered_export(&image).unwrap();
    assert_eq!(altered.len(), image.len());
    assert_eq!(
        altered.iter().zip(&image).filter(|(a, b)| a != b).count(),
        1
    );
    assert!(altered_export(b"none").is_err());
    assert!(windows_path(Path::new("/a b")).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
}

#[test]
#[ignore = "explicit opt-in; Wine 11.22 builtin baseline only; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "baseline")?;
    lane(&root, &work, target, None).map(|_| ())
}

#[test]
#[ignore = "explicit opt-in; builtin baseline, fresh native build, paired comparison; mandatory bwrap"]
fn native_msvcp140_codecvt_ids_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "paired")?;
    let builtin = lane(&root, &work, target, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, Some(&image))?;
    if builtin != native {
        return Err("builtin and native traces differ".into());
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native traces identical (2x21 main lines, 24 entry rows each); native-reference, altered-export and missing-native controls; mandatory kill/wait cleanup\n",
            target.triple()
        ),
    )
}
