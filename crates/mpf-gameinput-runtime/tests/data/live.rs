fn expected(target: Target) -> String {
    let mut s = String::from("loader repeat=1\nexports base=1 functions=3 names=3 exact=1 absent=12\nmetadata resources=0\n");
    s.push_str(if target == Target::X86 {
        "stack-control cdecl-delta=12,4\n"
    } else {
        "stack-control x64-not-applicable\n"
    });
    for (which, result) in ["80004001", "00000001", "80040111"].iter().enumerate() {
        for i in 0..12 {
            let error = if i % 2 == 0 { "12345678" } else { "87654321" };
            s.push_str(&format!(
                "call {which} {i} result={result} error={error} unchanged=1 stack=0\n"
            ));
        }
    }
    s.push_str("loader thread-attach-detach=1\nloader free-reload-free=1\n");
    s
}

const COLD_CONTROL: &str =
    "cold case=control outcome=exception code=c0000005 params=2 op=0 fault=12345000 unchanged=1";
const COLD_VALID: &str =
    "cold case=valid outcome=return hr=80040111 error=12345678 unchanged=1 stack=0";

fn verify_cold(trace: &str) -> Result<()> {
    let rows: Vec<_> = trace.lines().collect();
    if rows.len() != 4 || rows[0] != COLD_CONTROL || rows[1] != COLD_VALID || !trace.ends_with('\n')
    {
        return Err(format!("unexpected cold control/valid trace: {trace:?}"));
    }
    for (index, case) in ["clsid", "riid"].iter().enumerate() {
        let wine = format!("cold case={case} outcome=exception code=c0000005 params=2 op=0 fault=1234500f unchanged=1");
        if rows[index + 2] != wine {
            return Err(format!(
                "unexpected cold {case} observation: {}",
                rows[index + 2]
            ));
        }
    }
    Ok(())
}

fn trace_differences(a: &str, b: &str) -> String {
    let left: Vec<_> = a.lines().collect();
    let right: Vec<_> = b.lines().collect();
    let mut result = String::new();
    for index in 0..left.len().max(right.len()) {
        let wine = left.get(index).copied().unwrap_or("<missing>");
        let native = right.get(index).copied().unwrap_or("<missing>");
        if wine != native {
            result.push_str(&format!(
                "row {}: left:  {wine}\nrow {}: right: {native}\n",
                index + 1,
                index + 1
            ));
        }
    }
    result
}

fn session(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    target: Target,
    native: bool,
) -> Result<String> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let dest = work.join("gameinput.dll");
        io::copy(
            &mut File::open(root.join(target.candidate()))
                .map_err(|e| format!("candidate missing: {e}"))?,
            &mut new_file(&dest).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        audit_pe(&dest, target)?;
        windows_path(&dest)?
    } else {
        target.builtin().to_string()
    };
    let mut s = Session {
        root,
        work,
        server,
        native,
        active: true,
    };
    let result = (|| -> Result<String> {
        checked(
            s.command(wine, "100s")
                .env("WINEDLLOVERRIDES", "gameinput=b")
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let image = if native {
            s.work.join("gameinput.dll")
        } else {
            s.work.join(target.prefix_file())
        };
        audit_pe(&image, target)?;
        let actual = fs::read(&image).map_err(|e| e.to_string())?;
        image_kind(&actual, native)?;
        if !native {
            if actual != fs::read(target.installed()).map_err(|e| e.to_string())? {
                return Err("prefix builtin differs from installed Wine image".into());
            }
            write_new(
                &s.work.join("builtin-image-proof.txt"),
                format!("byte-identical to {}\n", target.installed()),
            )
            .map_err(|e| e.to_string())?;
        }
        checked(
            s.command(OsStr::new(target.objdump()), "10s")
                .arg("-p")
                .arg(&image),
            &s.work,
            "dll-pe",
        )?;
        let mut cold = String::new();
        for case in ["control", "valid", "clsid", "riid"] {
            let label = format!("cold-{case}");
            let status = logged(
                s.command(wine, "30s")
                    .arg(artifacts.join("probe.exe"))
                    .arg("--cold")
                    .arg(&dll)
                    .arg(case),
                &s.work,
                &label,
            )?;
            let row = text(&s.work.join(format!("{label}.stdout")))?;
            loaded(&text(&s.work.join(format!("{label}.stderr")))?, &dll)?;
            if !matches!(status.code(), Some(0 | 76))
                || row.lines().count() != 1
                || !row.starts_with(&format!("cold case={case} outcome="))
                || (status.code() == Some(76)) != row.contains("outcome=exception")
            {
                return Err(format!("invalid cold {case} result: {status}, {row:?}"));
            }
            cold.push_str(&row);
        }
        write_new(&s.work.join("cold.trace"), &cold).map_err(|e| e.to_string())?;
        verify_cold(&cold)?;
        let status = checked(
            s.command(wine, "90s")
                .arg(artifacts.join("probe.exe"))
                .arg(&dll),
            &s.work,
            "probe",
        );
        let trace = text(&s.work.join("probe.stdout"))?;
        write_new(&s.work.join("normalized.trace"), &trace).map_err(|e| e.to_string())?;
        status?;
        loaded(&text(&s.work.join("probe.stderr"))?, &dll)?;
        verify_trace(&trace, target)?;
        let mut entries = String::new();
        for reason in ENTRY_REASONS {
            for hook in 0..2 {
                for reserved in 0..2 {
                    let label = format!("entry-{reason:08x}-{hook}-{reserved}");
                    let status = checked(
                        s.command(wine, "30s")
                            .arg(artifacts.join("probe.exe"))
                            .arg("--entry")
                            .arg(&dll)
                            .arg(format!("{reason:08x}"))
                            .arg(hook.to_string())
                            .arg(reserved.to_string()),
                        &s.work,
                        &label,
                    );
                    entries.push_str(&text(&s.work.join(format!("{label}.stdout")))?);
                    status?;
                    loaded(&text(&s.work.join(format!("{label}.stderr")))?, &dll)?;
                }
            }
        }
        write_new(&s.work.join("entry.trace"), &entries).map_err(|e| e.to_string())?;
        verify_entry(&entries)?;
        Ok(format!("{trace}{entries}{cold}"))
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(t), Ok(())) => Ok(t),
        (a, b) => Err(format!(
            "probe={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}

#[test]
#[ignore = "requires Wine 11.22, pinned sources, bwrap and native builder"]
fn native_gameinput_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_GAMEINPUT_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_GAMEINPUT_RUNTIME_LIVE=1".into());
    }
    let options = Options::parse(
        env::var_os("MPF_GAMEINPUT_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_GAMEINPUT_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = root()?;
    let parent = artifact_parent(&root)?;
    let work = parent.join(format!(
        "{}-{}",
        options.target.triple(),
        std::process::id()
    ));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    eprintln!("artifacts: {}", work.display());
    write_new(&work.join("expected.trace"), expected(options.target)).map_err(|e| e.to_string())?;
    write_new(&work.join("entry-expected.trace"), expected_entry()).map_err(|e| e.to_string())?;
    checked(
        &mut bounded(&root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )
    .map_err(|e| format!("mandatory bwrap unavailable: {e}"))?;
    let wine = tool("MPF_WINE", "/usr/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let winebuild = tool("MPF_WINEBUILD", "/usr/bin/winebuild");
    let cargo = PathBuf::from(tool("MPF_CARGO", option_env!("CARGO").unwrap_or("cargo")));
    checked(
        bounded(&root, &work, &wine, "10s").arg("--version"),
        &work,
        "wine-version",
    )?;
    if text(&work.join("wine-version.stdout"))?.trim_end() != "wine-11.22" {
        return Err("expected wine-11.22".into());
    }
    source_audit(&root, &work, options.target, &winebuild)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.gcc()), "30s")
            .args([
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wshadow",
                "-Wstrict-prototypes",
                "-Wmissing-prototypes",
            ])
            .arg(root.join("crates/mpf-gameinput-runtime/tests/data/gameinput-runtime-oracle.c"))
            .arg("-o")
            .arg(work.join("probe.exe")),
        &work,
        "compile",
    )?;
    audit_pe(&work.join("probe.exe"), options.target)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    no_import(&text(&work.join("probe-pe.stdout"))?)?;
    let built = checked(&mut build(&root, &work, &cargo, options)?, &work, "build");
    let builtin = session(&root, &work, &wine, &server, options.target, false);
    let candidate = if built.is_ok() {
        session(&root, &work, &wine, &server, options.target, true)
    } else {
        Err("build failed; stale candidate not used".into())
    };
    match (built, builtin, candidate) {
        (Ok(()), Ok(a), Ok(b)) => {
            let differences = trace_differences(&a, &b);
            let report = if differences.is_empty() {
                "independently verified traces equal\n".to_string()
            } else {
                differences.clone()
            };
            write_new(&work.join("comparison.txt"), &report).map_err(|e| e.to_string())?;
            if !differences.is_empty() {
                return Err(format!(
                    "builtin/native mismatch:\n{differences}artifacts={}",
                    work.display()
                ));
            }
            eprintln!("{}: 42 baseline + 32 entry + 4 cold rows per DLL, exact paths and cleanup verified", options.target.triple());
            Ok(())
        }

        (build, builtin, candidate) => Err(format!(
            "build={:?}; builtin={:?}; candidate={:?}; artifacts={}",
            build.err(),
            builtin.err(),
            candidate.err(),
            work.display()
        )),
    }
}

#[test]
fn expected_traces_and_definitions_fail_closed() {
    for target in [Target::X64, Target::X86] {
        let trace = expected(target);
        assert_eq!(trace.lines().count(), 42);
        verify_trace(&trace, target).unwrap();
        assert!(verify_trace(&trace.replacen("unchanged=1", "unchanged=0", 1), target).is_err());
        assert!(verify_trace(&trace.replacen("stack=0", "stack=4", 1), target).is_err());
        assert!(verify_trace(&trace.replacen("error=12345678", "error=0", 1), target).is_err());
        assert!(verify_trace(&format!("{trace}extra\n"), target).is_err());
    }
    let entry = expected_entry();
    assert_eq!(entry.lines().count(), 32);
    verify_entry(&entry).unwrap();
    for (a, b) in [
        ("calls=1", "calls=0"),
        ("restored=1", "restored=0"),
        ("module=1", "module=0"),
        ("stack=0", "stack=4"),
    ] {
        assert!(verify_entry(&entry.replacen(a, b, 1)).is_err());
    }
    let x64 = "LIBRARY gameinput.dll\nEXPORTS\nGameInputCreate @1\nDllCanUnloadNow @2 PRIVATE\nDllGetClassObject @3 PRIVATE\n";
    let x86 = "LIBRARY gameinput.dll\nEXPORTS\nGameInputCreate@4 @1\nDllCanUnloadNow@0 @2 PRIVATE\nDllGetClassObject@12 @3 PRIVATE\n";
    definition(x64, Target::X64).unwrap();
    definition(x86, Target::X86).unwrap();
    assert!(definition(&x86.replace(" PRIVATE", ""), Target::X86).is_err());
    assert!(definition(x86, Target::X64).is_err());
    let native = "LIBRARY gameinput.dll\nEXPORTS\nGameInputCreate=mpf_GameInputCreate@4 @1\nDllCanUnloadNow=mpf_DllCanUnloadNow@0 @2 PRIVATE\nDllGetClassObject=mpf_DllGetClassObject@12 @3 PRIVATE\n";
    native_definition(native, Target::X86).unwrap();
    assert!(native_definition(&native.replace(" PRIVATE", ""), Target::X86).is_err());
    assert!(no_import("DLL Name: GAMEINPUT.dll\n").is_err());
    assert!(loaded("loaded module: x\nloaded module: x\n", "x").is_err());
    assert_eq!(
        portable_trace(&expected(Target::X64)),
        portable_trace(&expected(Target::X86))
    );
    let prefix = format!("{COLD_CONTROL}\n{COLD_VALID}\n");
    let wine = format!("{prefix}cold case=clsid outcome=exception code=c0000005 params=2 op=0 fault=1234500f unchanged=1\ncold case=riid outcome=exception code=c0000005 params=2 op=0 fault=1234500f unchanged=1\n");
    let native = format!("{prefix}cold case=clsid outcome=return hr=80040111 error=12345678 unchanged=1 stack=0\ncold case=riid outcome=return hr=80040111 error=12345678 unchanged=1 stack=0\n");
    verify_cold(&wine).unwrap();
    assert!(verify_cold(&native).is_err());
    assert!(verify_cold(&wine.replace("fault=12345000", "fault=00000000")).is_err());
    assert!(verify_cold(&wine.replace("error=12345678", "error=00000000")).is_err());
    assert_eq!(trace_differences(&wine, &native).lines().count(), 4);
    assert!(trace_differences(&wine, &wine).is_empty());
}

fn portable_trace(s: &str) -> String {
    s.lines()
        .filter(|line| !line.starts_with("stack-control "))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
#[ignore = "compares two completed live runs"]
fn compare_architectures() -> Result<()> {
    let root = root()?;
    let parent = root
        .join("target/gameinput-runtime-live-oracle")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut traces = Vec::new();
    for (var, target) in [
        ("MPF_GAMEINPUT_X64_RUN", Target::X64),
        ("MPF_GAMEINPUT_X86_RUN", Target::X86),
    ] {
        let run = PathBuf::from(
            env::var_os(var).ok_or_else(|| format!("set {var} to a completed run directory"))?,
        );
        let run = run.canonicalize().map_err(|e| e.to_string())?;
        if run.parent() != Some(parent.as_path())
            || !run
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|s| s.starts_with(&format!("{}-", target.triple())))
        {
            return Err(format!("invalid {var}: {}", run.display()));
        }
        for lane in ["builtin", "candidate"] {
            let dir = run.join(lane);
            let trace = text(&dir.join("normalized.trace"))?;
            verify_trace(&trace, target)?;
            let entry = text(&dir.join("entry.trace"))?;
            verify_entry(&entry)?;
            let cold = text(&dir.join("cold.trace"))?;
            verify_cold(&cold)?;
            for label in ["shutdown-kill", "shutdown-wait"] {
                if !text(&dir.join(format!("{label}.status")))?.contains("exit status: 0") {
                    return Err(format!("cleanup failed: {}", dir.display()));
                }
            }
            traces.push(format!("{}{entry}{cold}", portable_trace(&trace)));
        }
    }
    let mut failures = String::new();
    for (label, left, right) in [
        ("builtin x64/x86", 0, 2),
        ("native x64/x86", 1, 3),
        ("x64 builtin/native", 0, 1),
        ("x86 builtin/native", 2, 3),
    ] {
        let differences = trace_differences(&traces[left], &traces[right]);
        if differences.is_empty() {
            eprintln!("{label}: equal");
        } else {
            failures.push_str(&format!("{label} mismatch:\n{differences}"));
        }
    }
    if !failures.is_empty() {
        return Err(failures);
    }
    eprintln!("four independently verified traces match across 41 portable baseline, 32 entry and 4 cold rows; x86 stack controls checked separately");
    Ok(())
}
