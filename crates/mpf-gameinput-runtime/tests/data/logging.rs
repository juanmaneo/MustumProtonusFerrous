const DEBUG_CASES: [(&str, &str); 3] = [
    ("off", "-all"),
    ("fixme", "-all,fixme+ginput"),
    ("nofixme", "-all,+ginput,fixme-ginput"),
];
const LOG_SCENARIOS: [&str; 8] = [
    "control",
    "valid",
    "clsid",
    "riid",
    "both",
    "warm-clsid",
    "warm-riid",
    "warm-both",
];

fn build_logging_probe(root: &Path, work: &Path, target: Target) -> Result<()> {
    let flags = [
        "-fms-extensions",
        "-std=c11",
        "-O1",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wshadow",
        "-Wstrict-prototypes",
        "-Wmissing-prototypes",
    ];
    let source = root.join("crates/mpf-gameinput-runtime/tests/data/logging-probe.c");
    let clang = OsStr::new("/usr/bin/clang");
    if target == Target::X86 {
        write_new(
            &work.join("seh-handler.def"),
            "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n",
        )
        .map_err(|e| e.to_string())?;
        checked(
            bounded(root, work, clang, "30s")
                .arg("--target=i686-w64-windows-gnu")
                .args(flags)
                .arg("-E")
                .arg(&source)
                .arg("-o")
                .arg(work.join("logging.i")),
            work,
            "logging-preprocess",
        )?;
        checked(
            bounded(root, work, clang, "30s")
                .arg("--target=i686-pc-windows-msvc")
                .args(flags)
                .arg("-c")
                .arg(work.join("logging.i"))
                .arg("-o")
                .arg(work.join("logging-msvc.o")),
            work,
            "logging-compile",
        )?;
        checked(
            bounded(
                root,
                work,
                OsStr::new("/usr/bin/i686-w64-mingw32-objcopy"),
                "30s",
            )
            .arg("--remove-section=.sxdata")
            .arg(work.join("logging-msvc.o"))
            .arg(work.join("logging.o")),
            work,
            "logging-objcopy",
        )?;
        checked(
            bounded(
                root,
                work,
                OsStr::new("/usr/bin/i686-w64-mingw32-dlltool"),
                "30s",
            )
            .arg("-d")
            .arg(work.join("seh-handler.def"))
            .arg("-l")
            .arg(work.join("libseh-handler.a")),
            work,
            "logging-dlltool",
        )?;
    } else {
        checked(
            bounded(root, work, clang, "30s")
                .arg("--target=x86_64-w64-windows-gnu")
                .args(flags)
                .arg("-c")
                .arg(&source)
                .arg("-o")
                .arg(work.join("logging.o")),
            work,
            "logging-compile",
        )?;
    }
    let mut link = bounded(root, work, OsStr::new(target.gcc()), "30s");
    link.arg("-Wl,--fatal-warnings").arg(work.join("logging.o"));
    if target == Target::X86 {
        link.arg(work.join("libseh-handler.a"));
    }
    link.arg("-o").arg(work.join("logging.exe"));
    checked(&mut link, work, "logging-link")?;
    audit_pe(&work.join("logging.exe"), target)?;
    checked(
        bounded(root, work, OsStr::new(target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("logging.exe")),
        work,
        "logging-probe-pe",
    )?;
    no_import(&text(&work.join("logging-probe-pe.stdout"))?)
}

fn logging_session(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    target: Target,
    native: bool,
) -> Result<()> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let dest = work.join("gameinput.dll");
        io::copy(
            &mut File::open(root.join(target.candidate())).map_err(|e| e.to_string())?,
            &mut new_file(&dest).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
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
    let result = (|| -> Result<()> {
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
        let bytes = fs::read(&image).map_err(|e| e.to_string())?;
        image_kind(&bytes, native)?;
        if !native && bytes != fs::read(target.installed()).map_err(|e| e.to_string())? {
            return Err("builtin differs from installed Wine".into());
        }
        let mut failures = Vec::new();
        for (debug, setting) in DEBUG_CASES {
            for scenario in LOG_SCENARIOS {
                let label = format!("logging-{debug}-{scenario}");
                let status = logged(
                    s.command(wine, "30s")
                        .env("WINEDEBUG", setting)
                        .arg(artifacts.join("logging.exe"))
                        .arg(&dll)
                        .arg(scenario),
                    &s.work,
                    &label,
                );
                match status {
                    Ok(status) if status.success() => {
                        if let Err(e) =
                            loaded(&text(&s.work.join(format!("{label}.stderr")))?, &dll)
                        {
                            failures.push(format!("{label}: {e}"));
                        }
                    }
                    other => failures.push(format!("{label}: {other:?}")),
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (a, b) => Err(format!(
            "logging={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}

fn logging_run(builtin_only: bool) -> Result<()> {
    if env::var_os("MPF_GAMEINPUT_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_GAMEINPUT_RUNTIME_LIVE=1".into());
    }
    let options = Options::parse(
        env::var_os("MPF_GAMEINPUT_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_GAMEINPUT_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = root()?;
    let work = artifact_parent(&root)?.join(format!(
        "logging-{}-{}",
        options.target.triple(),
        std::process::id()
    ));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    eprintln!("logging artifacts: {}", work.display());
    checked(
        &mut bounded(&root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    let wine = tool("MPF_WINE", "/usr/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let winebuild = tool("MPF_WINEBUILD", "/usr/bin/winebuild");
    checked(
        bounded(&root, &work, &wine, "10s").arg("--version"),
        &work,
        "wine-version",
    )?;
    if text(&work.join("wine-version.stdout"))?.trim_end() != "wine-11.22" {
        return Err("expected wine-11.22".into());
    }
    source_audit(&root, &work, options.target, &winebuild)?;
    build_logging_probe(&root, &work, options.target)?;
    let builtin = logging_session(&root, &work, &wine, &server, options.target, false);
    if builtin_only {
        return builtin;
    }
    let cargo = PathBuf::from(tool("MPF_CARGO", option_env!("CARGO").unwrap_or("cargo")));
    let built = checked(&mut build(&root, &work, &cargo, options)?, &work, "build");
    let candidate = if built.is_ok() {
        logging_session(&root, &work, &wine, &server, options.target, true)
    } else {
        Err("candidate build failed".into())
    };
    if let (Ok(()), Ok(()), Ok(())) = (&builtin, &built, &candidate) {
        Ok(())
    } else {
        Err(format!(
            "builtin={:?}; build={:?}; candidate={:?}; artifacts={}",
            builtin.err(),
            built.err(),
            candidate.err(),
            work.display()
        ))
    }
}

#[test]
#[ignore = "requires installed Wine 11.22 and bwrap"]
fn wine_ginput_observations() -> Result<()> {
    logging_run(true)
}

#[test]
#[ignore = "requires installed Wine 11.22, bwrap and native builder"]
fn native_ginput_logging_matches_wine() -> Result<()> {
    logging_run(false)
}
