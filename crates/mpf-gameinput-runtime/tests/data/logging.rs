const DEBUG_CASES: [(&str, &str); 3] = [
    ("off", "-all"),
    ("fixme", "-all,fixme+ginput"),
    ("nofixme", "-all,+ginput,fixme-ginput"),
];
const LOG_SCENARIOS: [&str; 16] = [
    "control",
    "valid",
    "clsid",
    "riid",
    "both",
    "warm-clsid",
    "warm-riid",
    "warm-both",
    "null-clsid",
    "null-riid",
    "null-both",
    "low-clsid",
    "low-riid",
    "low-both",
    "null-low",
    "low-null",
];
const LOG_CASE_COUNT: usize = DEBUG_CASES.len() * LOG_SCENARIOS.len();

#[derive(Clone, Copy)]
enum LogStep {
    Class,
    Create,
    ControlFault,
    ClsidFault,
    RiidFault,
}

// Independent Wine 11.22 observations, not a trace learned from either live lane.
// Columns are LOG_SCENARIOS; rows are DEBUG_CASES. In particular, -all's lazy
// channel initialization is not equivalent to explicitly disabling FIXME.
const LOG_EXPECTATIONS: [[&[LogStep]; 16]; 3] = {
    use LogStep::{Class as R, ClsidFault as C, ControlFault as X, Create as G, RiidFault as I};
    [
        [
            &[X, R, R, R, R],
            &[R, R, R, R],
            &[C, C, R, R],
            &[I, I, R, R],
            &[I, I, R, R],
            &[G, R, R, R, R],
            &[G, R, R, R, R],
            &[G, R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
        ],
        [
            &[X, R, R, R, R],
            &[R, R, R, R],
            &[C, C, R, C],
            &[I, I, R, I],
            &[I, I, R, I],
            &[G, C, C, R, C],
            &[G, I, I, R, I],
            &[G, I, I, R, I],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
        ],
        [
            &[X, R, R, R, R],
            &[R, R, R, R],
            &[C, C, R, C],
            &[I, I, R, I],
            &[I, I, R, I],
            &[G, C, C, R, C],
            &[G, I, I, R, I],
            &[G, I, I, R, I],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
            &[R, R, R, R],
        ],
    ]
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct LoggingObservation {
    label: String,
    stdout: String,
    stderr: String,
}

#[derive(Debug)]
struct LoggingEvidence {
    observations: Vec<LoggingObservation>,
    failures: Vec<String>,
}

fn expected_logging(target: Target, debug: &str, scenario: &str) -> Result<LoggingObservation> {
    let d = DEBUG_CASES
        .iter()
        .position(|&(name, _)| name == debug)
        .ok_or("unknown debug case")?;
    let c = LOG_SCENARIOS
        .iter()
        .position(|&name| name == scenario)
        .ok_or("unknown logging scenario")?;
    let out = if target == Target::X86 {
        "34560004"
    } else {
        "0000000034560008"
    };
    let valid_clsid = "{01234567-89ab-cdef-0102-030405060708}";
    let valid_riid = "{fedcba98-7654-3210-0807-060504030201}";
    let (clsid, riid) = match scenario {
        "null-clsid" => ("(null)", valid_riid),
        "null-riid" => (valid_clsid, "(null)"),
        "null-both" => ("(null)", "(null)"),
        "low-clsid" => ("<guid-0x0001>", valid_riid),
        "low-riid" => (valid_clsid, "<guid-0x0001>"),
        "low-both" => ("<guid-0x0001>", "<guid-0x0001>"),
        "null-low" => ("(null)", "<guid-0x0001>"),
        "low-null" => ("<guid-0x0001>", "(null)"),
        _ => (valid_clsid, valid_riid),
    };
    let mut stdout = format!("case {scenario}\r\n");
    let mut stderr = String::from("loaded module: <DLL>\r\n");
    for (step, expected) in LOG_EXPECTATIONS[d][c].iter().enumerate() {
        let (kind, outcome) = match expected {
            LogStep::Class => (0, "return=80040111".to_string()),
            LogStep::Create => (1, "return=80004001".to_string()),
            LogStep::ControlFault => (
                2,
                "exception=c0000005 flags=00000000 params=2 op=0 fault=12345000".to_string(),
            ),
            LogStep::ClsidFault => (
                0,
                "exception=c0000005 flags=00000000 params=2 op=0 fault=1234500f".to_string(),
            ),
            LogStep::RiidFault => (
                0,
                "exception=c0000005 flags=00000000 params=2 op=0 fault=2345600f".to_string(),
            ),
        };
        // An exception row is emitted only after caller __except unwinds; exact
        // end markers, restored SP and all subsequent calls prove continuation.
        stdout.push_str(&format!(
            "step {step} kind={kind} {outcome} error=12345678 guards=1 stack=1\r\n"
        ));
        stderr.push_str(&format!("probe-step {scenario} {step} begin\r\n"));
        if debug == "fixme" {
            // Every non-warm scenario makes a valid-GUID control call at step 2.
            let (clsid, riid) = if step == 2 {
                (valid_clsid, valid_riid)
            } else {
                (clsid, riid)
            };
            match expected {
                LogStep::Class => stderr.push_str(&format!("<TID>:fixme:ginput:DllGetClassObject clsid {clsid}, riid {riid}, out {out} stub!\n")),
                LogStep::Create => stderr.push_str(&format!("<TID>:fixme:ginput:GameInputCreate out {out}, stub!\n")),
                _ => (),
            }
        }
        stderr.push_str(&format!("probe-step {scenario} {step} end\r\n"));
    }
    Ok(LoggingObservation {
        label: format!("logging-{debug}-{scenario}"),
        stdout,
        stderr,
    })
}

fn normalize_logging_stderr(stderr: &str, dll: &str) -> Result<String> {
    let rest = stderr
        .strip_prefix(&format!("loaded module: {dll}\r\n"))
        .ok_or_else(|| format!("missing exact loader path {dll:?}"))?;
    let mut normalized = String::from("loaded module: <DLL>\r\n");
    let mut thread = None;
    for line in rest.split_inclusive('\n') {
        if let Some((id, message)) = line.split_once(':') {
            if message.starts_with("fixme:ginput:") {
                if !(4..=8).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(format!("invalid raw logging thread ID: {id:?}"));
                }
                if thread.is_some_and(|previous| previous != id) {
                    return Err("multiple logging threads in single-threaded probe".into());
                }
                thread = Some(id);
                normalized.push_str("<TID>:");
                normalized.push_str(message);
                continue;
            }
        }
        normalized.push_str(line);
    }
    Ok(normalized)
}

fn exact_logging(channel: &str, expected: &str, actual: &str) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    let a: Vec<_> = expected.split_inclusive('\n').collect();
    let b: Vec<_> = actual.split_inclusive('\n').collect();
    let first = (0..a.len().max(b.len()))
        .find(|&i| a.get(i) != b.get(i))
        .unwrap();
    Err(format!(
        "{channel} row {}: expected {:?}, got {:?} ({} vs {} bytes)",
        first + 1,
        a.get(first),
        b.get(first),
        expected.len(),
        actual.len()
    ))
}

fn verify_logging(
    observation: &LoggingObservation,
    target: Target,
    debug: &str,
    scenario: &str,
) -> Result<()> {
    let expected = expected_logging(target, debug, scenario)?;
    if observation.label != expected.label {
        return Err(format!("case label mismatch: {:?}", observation.label));
    }
    let stdout = exact_logging("stdout", &expected.stdout, &observation.stdout);
    let stderr = exact_logging("stderr", &expected.stderr, &observation.stderr);
    match (stdout, stderr) {
        (Ok(()), Ok(())) => Ok(()),
        (a, b) => Err(format!(
            "{}; {}",
            a.err().unwrap_or_default(),
            b.err().unwrap_or_default()
        )),
    }
}

fn compare_logging(a: &[LoggingObservation], b: &[LoggingObservation]) -> Result<()> {
    if a.len() != LOG_CASE_COUNT || b.len() != LOG_CASE_COUNT {
        return Err(format!(
            "incomplete logging comparison: {} builtin / {} native cases",
            a.len(),
            b.len()
        ));
    }
    let mut failures = Vec::new();
    for (index, ((debug, _), scenario)) in DEBUG_CASES
        .iter()
        .flat_map(|debug| LOG_SCENARIOS.iter().map(move |scenario| (debug, scenario)))
        .enumerate()
    {
        let label = format!("logging-{debug}-{scenario}");
        if a[index].label != label || b[index].label != label {
            failures.push(format!("case {index} missing/reordered: {label}"));
        }
        for (channel, left, right) in [
            ("stdout", &a[index].stdout, &b[index].stdout),
            ("stderr", &a[index].stderr, &b[index].stderr),
        ] {
            if let Err(e) = exact_logging(channel, left, right) {
                failures.push(format!("{label}: {e}"));
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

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
            .arg("--temp-prefix")
            .arg(work.join("seh-temp"))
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
) -> Result<LoggingEvidence> {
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
    let result = (|| -> Result<LoggingEvidence> {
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
        let mut observations = Vec::new();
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
                let mut case_failures = Vec::new();
                let observation = (|| -> Result<LoggingObservation> {
                    // Do not use text(): CRLF from the probe and LF from Wine's
                    // logger are part of the byte-exact observations.
                    let stdout = fs::read_to_string(s.work.join(format!("{label}.stdout")))
                        .map_err(|e| e.to_string())?;
                    let raw_stderr = fs::read_to_string(s.work.join(format!("{label}.stderr")))
                        .map_err(|e| e.to_string())?;
                    let stderr = match normalize_logging_stderr(&raw_stderr, &dll) {
                        Ok(stderr) => stderr,
                        Err(e) => {
                            case_failures.push(e);
                            raw_stderr
                        }
                    };
                    write_new(&s.work.join(format!("{label}.normalized.stdout")), &stdout)
                        .map_err(|e| e.to_string())?;
                    write_new(&s.work.join(format!("{label}.normalized.stderr")), &stderr)
                        .map_err(|e| e.to_string())?;
                    Ok(LoggingObservation {
                        label: label.clone(),
                        stdout,
                        stderr,
                    })
                })();
                match status {
                    Ok(status) if status.code() == Some(0) => (),
                    other => case_failures.push(format!("exit status: {other:?}")),
                }
                match observation {
                    Ok(observation) => {
                        if let Err(e) = verify_logging(&observation, target, debug, scenario) {
                            case_failures.push(e);
                        }
                        observations.push(observation);
                    }
                    Err(e) => case_failures.push(e),
                }
                if !case_failures.is_empty() {
                    failures.push(format!("{label}: {}", case_failures.join("; ")));
                }
            }
        }
        let report = format!(
            "{}: {}/{LOG_CASE_COUNT} cases independently verified; {} observations captured\n{}\n",
            if native { "native" } else { "builtin" },
            LOG_CASE_COUNT - failures.len(),
            observations.len(),
            failures.join("\n")
        );
        write_new(&s.work.join("verification.txt"), &report).map_err(|e| e.to_string())?;
        eprint!("{report}");
        Ok(LoggingEvidence {
            observations,
            failures,
        })
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(evidence), Ok(())) => Ok(evidence),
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
    for (debug, _) in DEBUG_CASES {
        for scenario in LOG_SCENARIOS {
            let expected = expected_logging(options.target, debug, scenario)?;
            write_new(
                &work.join(format!("{}.expected.stdout", expected.label)),
                &expected.stdout,
            )
            .map_err(|e| e.to_string())?;
            write_new(
                &work.join(format!("{}.expected.stderr", expected.label)),
                &expected.stderr,
            )
            .map_err(|e| e.to_string())?;
        }
    }
    let builtin = logging_session(&root, &work, &wine, &server, options.target, false);
    if builtin_only {
        return builtin.and_then(|evidence| {
            if evidence.failures.is_empty() {
                Ok(())
            } else {
                Err(evidence.failures.join("\n"))
            }
        });
    }
    let cargo = PathBuf::from(tool("MPF_CARGO", option_env!("CARGO").unwrap_or("cargo")));
    let built = checked(&mut build(&root, &work, &cargo, options)?, &work, "build");
    let candidate = if built.is_ok() {
        logging_session(&root, &work, &wine, &server, options.target, true)
    } else {
        Err("candidate build failed".into())
    };
    // Compare captured observations even if independent assertions failed.
    let comparison = match (&builtin, &candidate) {
        (Ok(a), Ok(b)) => compare_logging(&a.observations, &b.observations),
        _ => Err("incomplete lanes; cannot compare logging observations".into()),
    };
    write_new(
        &work.join("comparison.txt"),
        match &comparison {
            Ok(()) => format!(
                "{LOG_CASE_COUNT} byte-exact builtin/native stdout and stderr pairs equal\n"
            ),
            Err(e) => format!("{e}\n"),
        },
    )
    .map_err(|e| e.to_string())?;
    let mut failures = Vec::new();
    for (lane, result) in [("builtin", builtin), ("native", candidate)] {
        match result {
            Ok(evidence) => failures.extend(
                evidence
                    .failures
                    .into_iter()
                    .map(|e| format!("{lane}: {e}")),
            ),
            Err(e) => failures.push(format!("{lane}: {e}")),
        }
    }
    if let Err(e) = built {
        failures.push(e);
    }
    if let Err(e) = comparison {
        failures.push(format!("comparison: {e}"));
    }
    if failures.is_empty() {
        eprintln!("{}: 48 cases, 204 steps, 49 debug lines per DLL independently verified and equal; exact paths and cleanup verified", options.target.triple());
        Ok(())
    } else {
        Err(format!(
            "{}\nartifacts={}",
            failures.join("\n"),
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

#[test]
fn logging_expected_matrix_and_normalization_are_exact() {
    for target in [Target::X64, Target::X86] {
        let mut observations = Vec::new();
        let mut steps = 0;
        let mut exceptions = 0;
        let mut messages = 0;
        for (debug, _) in DEBUG_CASES {
            for scenario in LOG_SCENARIOS {
                let expected = expected_logging(target, debug, scenario).unwrap();
                verify_logging(&expected, target, debug, scenario).unwrap();
                steps += expected.stdout.matches("step ").count();
                exceptions += expected.stdout.matches("exception=").count();
                messages += expected.stderr.matches("<TID>:").count();
                for dll in [
                    target.builtin(),
                    "Z:\\repo\\target\\candidate\\gameinput.dll",
                ] {
                    for id in ["0004", "01ac", "1234abcd"] {
                        let raw = expected.stderr.replace("<DLL>", dll).replace("<TID>", id);
                        assert_eq!(
                            normalize_logging_stderr(&raw, dll).unwrap(),
                            expected.stderr
                        );
                        assert!(normalize_logging_stderr(&raw, "wrong-path.dll").is_err());
                    }
                }
                observations.push(expected);
            }
        }
        assert_eq!(
            (observations.len(), steps, exceptions, messages),
            (48, 204, 45, 49)
        );
        compare_logging(&observations, &observations).unwrap();
        assert!(compare_logging(&observations[..LOG_CASE_COUNT - 1], &observations).is_err());
        let mut reordered = observations.clone();
        reordered.swap(0, 1);
        assert!(compare_logging(&observations, &reordered).is_err());
        let mut extra = observations.clone();
        extra.push(observations[0].clone());
        assert!(compare_logging(&observations, &extra).is_err());
        let mut changed = observations.clone();
        changed[0].stdout.push_str("extra\r\n");
        assert!(compare_logging(&observations, &changed).is_err());
        changed = observations.clone();
        changed[0].stderr.push_str("1234:fixme:ginput:extra\n");
        assert!(compare_logging(&observations, &changed).is_err());
    }
    let off = expected_logging(Target::X86, "off", "clsid").unwrap();
    assert_eq!(off.stdout, concat!(
        "case clsid\r\n",
        "step 0 kind=0 exception=c0000005 flags=00000000 params=2 op=0 fault=1234500f error=12345678 guards=1 stack=1\r\n",
        "step 1 kind=0 exception=c0000005 flags=00000000 params=2 op=0 fault=1234500f error=12345678 guards=1 stack=1\r\n",
        "step 2 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n",
        "step 3 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n"));
    assert!(expected_logging(Target::X86, "other", "clsid").is_err());
    assert!(expected_logging(Target::X86, "off", "warm-valid").is_err());
}

#[test]
fn logging_normal_guid_arguments_have_exact_literals_and_returns() {
    let valid =
        "clsid {01234567-89ab-cdef-0102-030405060708}, riid {fedcba98-7654-3210-0807-060504030201}";
    let cases = [
        ("valid", valid),
        (
            "null-clsid",
            "clsid (null), riid {fedcba98-7654-3210-0807-060504030201}",
        ),
        (
            "null-riid",
            "clsid {01234567-89ab-cdef-0102-030405060708}, riid (null)",
        ),
        ("null-both", "clsid (null), riid (null)"),
        (
            "low-clsid",
            "clsid <guid-0x0001>, riid {fedcba98-7654-3210-0807-060504030201}",
        ),
        (
            "low-riid",
            "clsid {01234567-89ab-cdef-0102-030405060708}, riid <guid-0x0001>",
        ),
        ("low-both", "clsid <guid-0x0001>, riid <guid-0x0001>"),
        ("null-low", "clsid (null), riid <guid-0x0001>"),
        ("low-null", "clsid <guid-0x0001>, riid (null)"),
    ];
    for (target, out) in [(Target::X64, "0000000034560008"), (Target::X86, "34560004")] {
        for (scenario, arguments) in cases {
            let stdout = format!(
                "case {scenario}\r\n{}",
                concat!(
                    "step 0 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n",
                    "step 1 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n",
                    "step 2 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n",
                    "step 3 kind=0 return=80040111 error=12345678 guards=1 stack=1\r\n"
                )
            );
            for debug in ["off", "fixme", "nofixme"] {
                let mut stderr = String::from("loaded module: <DLL>\r\n");
                for step in 0..4 {
                    stderr.push_str(&format!("probe-step {scenario} {step} begin\r\n"));
                    if debug == "fixme" {
                        let arguments = if step == 2 { valid } else { arguments };
                        stderr.push_str(&format!(
                            "<TID>:fixme:ginput:DllGetClassObject {arguments}, out {out} stub!\n"
                        ));
                    }
                    stderr.push_str(&format!("probe-step {scenario} {step} end\r\n"));
                }
                let expected = expected_logging(target, debug, scenario).unwrap();
                assert_eq!(expected.stdout, stdout, "{} stdout", expected.label);
                assert_eq!(expected.stderr, stderr, "{} stderr", expected.label);
            }
        }
    }
    assert!(expected_logging(Target::X64, "fixme", "warm-null-both").is_err());
    assert!(expected_logging(Target::X86, "fixme", "warm-low-both").is_err());
}

#[test]
fn logging_rejects_every_missing_mutated_or_extra_output_line() {
    for target in [Target::X64, Target::X86] {
        for (debug, _) in DEBUG_CASES {
            for scenario in LOG_SCENARIOS {
                let expected = expected_logging(target, debug, scenario).unwrap();
                for is_stdout in [true, false] {
                    let original = if is_stdout {
                        &expected.stdout
                    } else {
                        &expected.stderr
                    };
                    let lines: Vec<_> = original.split_inclusive('\n').collect();
                    for index in 0..lines.len() {
                        for replacement in [
                            "".to_string(),
                            format!("MUTATED {}", lines[index]),
                            format!("{}{}", lines[index], lines[index]),
                        ] {
                            let mut changed = expected.clone();
                            let mut altered = lines.clone();
                            altered[index] = &replacement;
                            if is_stdout {
                                changed.stdout = altered.concat();
                            } else {
                                changed.stderr = altered.concat();
                            }
                            assert!(
                                verify_logging(&changed, target, debug, scenario).is_err(),
                                "accepted changed {} row {index} in {}",
                                if is_stdout { "stdout" } else { "stderr" },
                                expected.label
                            );
                        }
                    }
                    // Includes case, HRESULT, fault/flags/params/op, last-error,
                    // guards, stack, unwind continuation, GUIDs, pointer width,
                    // punctuation, casing and exact CRLF/LF/final-newline bytes.
                    for index in 0..original.len() {
                        let mut bytes = original.as_bytes().to_vec();
                        bytes[index] = if bytes[index] == b'X' { b'Y' } else { b'X' };
                        let mut changed = expected.clone();
                        if is_stdout {
                            changed.stdout = String::from_utf8(bytes).unwrap();
                        } else {
                            changed.stderr = String::from_utf8(bytes).unwrap();
                        }
                        assert!(
                            verify_logging(&changed, target, debug, scenario).is_err(),
                            "accepted changed byte {index} in {}",
                            expected.label
                        );
                    }
                    for extra in [
                        "\n",
                        "extra\r\n",
                        "1234:trace:ginput:extra\n",
                        "1234:fixme:ginput:extra\n",
                    ] {
                        let mut changed = expected.clone();
                        if is_stdout {
                            changed.stdout.push_str(extra);
                        } else {
                            changed.stderr.push_str(extra);
                        }
                        assert!(verify_logging(&changed, target, debug, scenario).is_err());
                    }
                }
                let mut changed = expected.clone();
                changed.label.push('X');
                assert!(verify_logging(&changed, target, debug, scenario).is_err());
            }
        }
    }
}

#[test]
fn logging_normalizer_does_not_hide_invalid_debug_or_loader_evidence() {
    let target = Target::X64;
    let dll = target.builtin();
    let expected = expected_logging(target, "fixme", "valid").unwrap();
    let raw = expected
        .stderr
        .replace("<DLL>", dll)
        .replace("<TID>", "01ac");
    for changed in [
        raw.replace("01ac:", "<TID>:"),
        raw.replace("01ac:", "nothex:"),
        raw.replace("01ac:", "abc:"),
        raw.replace("01ac:", "123456789:"),
        raw.replacen("01ac:", "01ad:", 1),
        raw.replace("fixme:ginput:", "trace:ginput:"),
        raw.replace("fixme:ginput:", "fixme:other:"),
        raw.replace("DllGetClassObject", "dllgetclassobject"),
        raw.replace("stub!\n", "stub!\r\n"),
        raw.replace("gameinput.dll", "other.dll"),
        raw.replace("loaded module: ", "loaded module: x"),
        format!("{raw}loaded module: {dll}\r\n"),
        format!("{raw}01ac:fixme:ginput:GameInputCreate out 0000000034560008, stub!\n"),
    ] {
        let rejected = normalize_logging_stderr(&changed, dll).and_then(|stderr| {
            verify_logging(
                &LoggingObservation {
                    stderr,
                    ..expected.clone()
                },
                target,
                "fixme",
                "valid",
            )
        });
        assert!(
            rejected.is_err(),
            "accepted corrupted raw stderr: {changed:?}"
        );
    }
    for debug in ["off", "nofixme"] {
        let expected = expected_logging(target, debug, "valid").unwrap();
        let raw = expected.stderr.replace("<DLL>", dll);
        let raw = format!("{raw}01ac:fixme:ginput:DllGetClassObject extra\n");
        let stderr = normalize_logging_stderr(&raw, dll).unwrap();
        assert!(verify_logging(
            &LoggingObservation { stderr, ..expected },
            target,
            debug,
            "valid"
        )
        .is_err());
    }
}
