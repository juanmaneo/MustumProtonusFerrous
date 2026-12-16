const SPEC: &str =
    "@ stdcall DsRoleFreeMemory(ptr)\n@ stdcall DsRoleGetPrimaryDomainInformation(wstr long ptr)\n";
const SOURCES: [(&str, &str); 5] = [
    (
        "dlls/dsrole/dsrole.c",
        "9b8b639ce08976dc565a842b3ec46b3ad5605d663f8a3699d5a87785a866494b",
    ),
    (
        "dlls/dsrole/dsrole.spec",
        "a5167faa6e78989e874c2e1974450b483d6bb08544a0f4e2b2a7812f58850eaa",
    ),
    (
        "dlls/dsrole/Makefile.in",
        "3f27af0b17d689fb7f175f56db660ac2c36a4085050d5e1792ec42b793534ba9",
    ),
    (
        "include/dsrole.h",
        "5f72863cd9353e5cd0f7d2bc96ba8fb2731218fdef4e137a62f278caafd2d09b",
    ),
    (
        "include/ntsecapi.h",
        "bb825d0eca3e22e7778d142ed88f2a4c10f1edea648a2471af19956f449717e4",
    ),
];

fn definition(s: &str, target: Target) -> Result<()> {
    let rows: Vec<_> = s
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with(';'))
        .collect();
    let expected = match target {
        Target::X64 => [
            "LIBRARY dsrole.dll",
            "EXPORTS",
            "DsRoleFreeMemory @1",
            "DsRoleGetPrimaryDomainInformation @2",
        ],
        Target::X86 => [
            "LIBRARY dsrole.dll",
            "EXPORTS",
            "DsRoleFreeMemory@4 @1",
            "DsRoleGetPrimaryDomainInformation@12 @2",
        ],
    };
    if rows != expected {
        return Err(format!("unexpected winebuild definition: {rows:?}"));
    }
    Ok(())
}
fn expected(target: Target) -> String {
    let mut out =
        String::from("loader repeat=1\nexports exact=1 missing=9\nresources directory-empty=1\n");
    out.push_str(match target {
        Target::X86 => "stack-control cdecl-delta=12,4\n",
        Target::X64 => "stack-control x64-not-applicable\n",
    });
    out.push_str("abi offsets=1\n");
    for i in 0..5 {
        out.push_str(&format!(
            "invalid {i} untouched=1 null=1 noaccess=1 stack=0\n"
        ));
    }
    for i in 1..=3 {
        out.push_str(&format!("null-output {i} invalid-parameter=1 stack=0\n"));
    }
    for i in 2..=3 {
        out.push_str(&format!("level {i} not-implemented=1 null=1 stack=0\n"));
    }
    for i in 0..12 {
        out.push_str(&format!(
            "basic {i} lsa=1 len=1 offset=1 zero=1 heap=1 free=1 stack=0\n"
        ));
    }
    out.push_str("free-null matches-process-heap=1 stack=0\n");
    for i in 0..4 {
        out.push_str(&format!(
            "fault {i} sequence=1 result=1 output=1 length=1 stack=0\n"
        ));
    }
    out.push_str("free-null-heap forwarded=1 stack=0\nfault-hooks restored=1\nseh-control caller-catch-finally=1\n");
    for i in 0..2 {
        for level in 1..=3 {
            out.push_str(&format!(
                "seh-output {i} {level} write-fault=1 untouched=1 no-calls=1 unwind=1\n"
            ));
        }
    }
    for i in 1..4 {
        out.push_str(&format!(
            "seh-open {i} nonzero-fails=1 output-null=1 no-cleanup=1\n"
        ));
    }
    for i in 0..4 {
        out.push_str(&format!(
            "seh-query {i} status-ignored=1 close-release-errors-ignored=1\n"
        ));
    }
    out.push_str("seh-allocation-failure null=1 release-error-ignored=1\n");
    for i in 0..5 {
        out.push_str(&format!(
            "seh-query-fault {i} read-fault=1 output-null=1 no-cleanup=1 unwind=1\n"
        ));
    }
    out.push_str("seh-copy-fault no-release=1 allocation-reclaimed=1 unwind=1\nseh-late-output no-release=1 allocation-reclaimed=1 unwind=1\n");
    for hook in ['O', 'Q', 'C', 'A', 'R', 'F'] {
        out.push_str(&format!(
            "seh-hook {hook} propagated=1 sequence=1 output=1 unwind=1\n"
        ));
    }
    out.push_str("seh-hooks restored=1\nloader reload=1\n");
    out
}
fn verify_trace(trace: &str, target: Target) -> Result<()> {
    if trace == expected(target) {
        Ok(())
    } else {
        Err("trace differs from independently specified complete expectations".into())
    }
}
struct SessionOutput {
    traces: Vec<String>,
    versions: version_resource::Versions,
}
fn session(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    target: Target,
    native: bool,
    diagnostics: bool,
) -> Result<SessionOutput> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let dest = work.join("dsrole.dll");
        io::copy(
            &mut File::open(root.join(target.candidate()))
                .map_err(|e| format!("candidate missing: {e}"))?,
            &mut new_file(&dest).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        audit_pe(&dest, target)?;
        windows_path(&dest)?
    } else {
        target.builtin().to_owned()
    };
    let mut s = Session {
        root,
        work,
        server,
        native,
        active: true,
    };
    let result = (|| -> Result<SessionOutput> {
        checked(
            s.command(wine, "100s")
                .env("WINEDLLOVERRIDES", "dsrole=b")
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let image = if native {
            s.work.join("dsrole.dll")
        } else {
            s.work.join(target.prefix_file())
        };
        audit_pe(&image, target)?;
        let bytes = fs::read(&image).map_err(|e| e.to_string())?;
        image_kind(&bytes, native)?;
        if !native {
            if bytes != fs::read(target.installed()).map_err(|e| e.to_string())? {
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
        let mut traces = if diagnostics {
            diagnostics::run(&s, artifacts, wine, &dll, target)?
        } else {
            Vec::new()
        };
        for i in 0..if diagnostics { 0 } else { 2 } {
            let label = format!("probe-{i}");
            let status = checked(
                s.command(wine, "90s")
                    .arg(artifacts.join("probe.exe"))
                    .arg("--probe")
                    .arg(&dll),
                &s.work,
                &label,
            );
            let trace = text(&s.work.join(format!("{label}.stdout")))?;
            status?;
            loaded(&text(&s.work.join(format!("{label}.stderr")))?, &dll)?;
            verify_trace(&trace, target)?;
            traces.push(trace);
        }
        checked(
            s.command(wine, "30s")
                .arg(artifacts.join("probe.exe"))
                .arg("--versions")
                .arg(&dll),
            &s.work,
            "versions",
        )?;
        loaded(&text(&s.work.join("versions.stderr"))?, &dll)?;
        let versions = version_resource::parse_trace(&text(&s.work.join("versions.stdout"))?)?;
        write_new(&s.work.join("version-semantics.txt"), versions.describe())
            .map_err(|e| e.to_string())?;
        let control = windows_path(&artifacts.join("no-version-control.dll"))?;
        checked(
            s.command(wine, "30s")
                .arg(artifacts.join("probe.exe"))
                .arg("--versions")
                .arg(&control),
            &s.work,
            "versions-control",
        )?;
        loaded(&text(&s.work.join("versions-control.stderr"))?, &control)?;
        let trace = text(&s.work.join("versions-control.stdout"))?;
        if trace != "versions count=0\n" || version_resource::parse_trace(&trace)?.count() != 0 {
            return Err("resource-less negative control failed".into());
        }
        Ok(SessionOutput { traces, versions })
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (a, b) => Err(format!(
            "probe={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}
fn source_audit(root: &Path, work: &Path, target: Target, winebuild: &OsStr) -> Result<()> {
    write_new(&work.join("wine-pin.txt"), format!("{PIN}\n")).map_err(|e| e.to_string())?;
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let label = format!("source-{i}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s")
                .arg(root.join("target/wine").join(name)),
            work,
            &label,
        )?;
        if text(&work.join(format!("{label}.stdout")))?
            .split_whitespace()
            .next()
            != Some(*hash)
        {
            return Err(format!("source hash mismatch: {name}"));
        }
    }
    let spec = root.join("target/wine/dlls/dsrole/dsrole.spec");
    if text(&spec)? != SPEC {
        return Err("spec mismatch".into());
    }
    checked(
        bounded(root, work, winebuild, "10s").arg("--version"),
        work,
        "winebuild-version",
    )?;
    if text(&work.join("winebuild-version.stdout"))?.trim_end() != "winebuild version 11.22" {
        return Err("wrong winebuild version".into());
    }
    checked(
        bounded(root, work, winebuild, "10s")
            .args(["--def", "-b", target.winebuild(), "-E"])
            .arg(spec),
        work,
        "wine-definition",
    )?;
    definition(&text(&work.join("wine-definition.stdout"))?, target)
}
#[test]
#[ignore = "requires explicit opt-in, pinned Wine 11.22, bwrap, MinGW and native DLL builder"]
fn native_dsrole_matches_wine_builtin() -> Result<()> {
    run_native_dsrole_oracle(false)
}

fn run_native_dsrole_oracle(diagnostics: bool) -> Result<()> {
    if env::var_os("MPF_DSROLE_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_DSROLE_RUNTIME_LIVE=1".into());
    }
    let options = Options::parse(
        env::var_os("MPF_DSROLE_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_DSROLE_RUNTIME_BUILD_STD").as_deref(),
    )?;
    if options.target == Target::X86 && !options.build_std {
        return Err("i686 requires MPF_DSROLE_RUNTIME_BUILD_STD=1".into());
    }
    let root = root()?;
    let parent = artifact_parent(&root)?;
    let work = parent.join(format!(
        "{}-{}-{}",
        if diagnostics { "diagnostics" } else { "main" },
        options.target.triple(),
        std::process::id()
    ));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    eprintln!("{} artifacts: {}", options.target.triple(), work.display());
    write_new(&work.join("expected.trace"), expected(options.target)).map_err(|e| e.to_string())?;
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
    let clang = tool("MPF_CLANG", "/usr/bin/clang");
    let source = root.join("crates/mpf-dsrole-runtime/tests/data/caller_seh.c");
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
    if options.target == Target::X86 {
        // Clang's GNU i686 SEH backend leaves scope labels unresolved. Use the
        // MSVC backend with MinGW headers and the same Win32 ABI, then discard
        // only optional SafeSEH metadata that GNU ld cannot consume.
        checked(
            bounded(&root, &work, &clang, "30s")
                .arg("--target=i686-w64-windows-gnu")
                .args(flags)
                .arg("-E")
                .arg(&source)
                .arg("-o")
                .arg(work.join("seh.i")),
            &work,
            "seh-preprocess",
        )?;
        checked(
            bounded(&root, &work, &clang, "30s")
                .arg("--target=i686-pc-windows-msvc")
                .args(flags)
                .arg("-c")
                .arg(work.join("seh.i"))
                .arg("-o")
                .arg(work.join("seh-msvc.o")),
            &work,
            "seh-compile",
        )?;
        checked(
            bounded(
                &root,
                &work,
                &tool("MPF_MINGW_OBJCOPY", "/usr/bin/i686-w64-mingw32-objcopy"),
                "30s",
            )
            .arg("--remove-section=.sxdata")
            .arg(work.join("seh-msvc.o"))
            .arg(work.join("seh.o")),
            &work,
            "seh-objcopy",
        )?;
        write_new(
            &work.join("seh-handler.def"),
            "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n",
        )
        .map_err(|e| e.to_string())?;
        checked(
            bounded(&root, &work, OsStr::new("/usr/bin/env"), "30s")
                .arg("--chdir")
                .arg(&work)
                .arg(tool(
                    "MPF_MINGW_DLLTOOL",
                    "/usr/bin/i686-w64-mingw32-dlltool",
                ))
                .arg("-d")
                .arg(work.join("seh-handler.def"))
                .arg("-l")
                .arg(work.join("libseh-handler.a")),
            &work,
            "seh-dlltool",
        )?;
    } else {
        checked(
            bounded(&root, &work, &clang, "30s")
                .arg("--target=x86_64-w64-windows-gnu")
                .args(flags)
                .arg("-c")
                .arg(&source)
                .arg("-o")
                .arg(work.join("seh.o")),
            &work,
            "seh-compile",
        )?;
    }
    let mut probe_compile = bounded(&root, &work, OsStr::new(options.target.gcc()), "30s");
    probe_compile
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(root.join("crates/mpf-dsrole-runtime/tests/data/dsrole-runtime-oracle.c"))
        .arg(work.join("seh.o"));
    if options.target == Target::X86 {
        probe_compile.arg(work.join("libseh-handler.a"));
    }
    checked(
        probe_compile
            .args(["-ladvapi32", "-o"])
            .arg(work.join("probe.exe")),
        &work,
        "compile",
    )?;
    audit_pe(&work.join("probe.exe"), options.target)?;
    if diagnostics {
        diagnostics::compile(&root, &work, options.target)?;
    }
    checked(
        bounded(&root, &work, OsStr::new(options.target.gcc()), "30s")
            .args([
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-shared",
                "-nostdlib",
                "-Wl,--entry,0",
            ])
            .arg(root.join("crates/mpf-dsrole-runtime/tests/data/no-version-control.c"))
            .arg("-o")
            .arg(work.join("no-version-control.dll")),
        &work,
        "compile-control",
    )?;
    audit_pe(&work.join("no-version-control.dll"), options.target)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    no_import(&text(&work.join("probe-pe.stdout"))?)?;
    // Preserve an independent builtin run even if the builder is unavailable; never load stale output.
    let built = checked(&mut build(&root, &work, &cargo, options)?, &work, "build");
    let builtin = session(
        &root,
        &work,
        &wine,
        &server,
        options.target,
        false,
        diagnostics,
    );
    let candidate = if built.is_ok() {
        session(
            &root,
            &work,
            &wine,
            &server,
            options.target,
            true,
            diagnostics,
        )
    } else {
        Err("candidate build failed; stale DLL not used".into())
    };
    match (built, builtin, candidate) {
        (Ok(()), Ok(a), Ok(b)) => {
            if a.traces != b.traces {
                return Err("validated normalized traces differ".into());
            }
            // dsrole's pinned build has no PE resource directory; both probes
            // independently verified that, so a pair of empty sets is meaningful.
            let result = if a.versions.count() == 0 && b.versions.count() == 0 {
                Ok(())
            } else {
                version_resource::compare(&a.versions, &b.versions)
            };
            write_new(
                &work.join("comparison.txt"),
                format!(
                    "traces equal; version resources {}: {result:?}\n",
                    a.versions.count()
                ),
            )
            .map_err(|e| e.to_string())?;
            result?;
            if diagnostics {
                eprintln!("both DLLs: six WINEDEBUG configurations, exact messages/silence, conversion/status/error/order; native: five helper SEH cases; {} matching version resources", a.versions.count());
            } else {
                eprintln!(
                    "both DLLs: two independent processes, {} rows each, {} matching version resources",
                    expected(options.target).lines().count(),
                    a.versions.count()
                );
            }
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
fn complete_trace_and_definitions_reject_mutation() {
    for t in [Target::X64, Target::X86] {
        let trace = expected(t);
        verify_trace(&trace, t).unwrap();
        assert!(verify_trace(&trace.replace("lsa=1", "lsa=0"), t).is_err());
        assert!(verify_trace(&trace.replace("stack=0", "stack=4"), t).is_err());
        assert!(verify_trace(&trace.replace("unwind=1", "unwind=0"), t).is_err());
        assert!(verify_trace(&trace.replace("status-ignored=1", "status-ignored=0"), t).is_err());
        assert!(verify_trace(trace.trim_end(), t).is_err());
        assert!(verify_trace(&(trace.clone() + "extra\n"), t).is_err());
    }
    let def = "LIBRARY dsrole.dll\nEXPORTS\nDsRoleFreeMemory@4 @1\nDsRoleGetPrimaryDomainInformation@12 @2\n";
    definition(def, Target::X86).unwrap();
    assert!(definition(def, Target::X64).is_err());
    assert!(definition(&def.replace("@12", "@8"), Target::X86).is_err());
}
