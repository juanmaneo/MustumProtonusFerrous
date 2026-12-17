use super::*;

fn w16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}
fn w32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
fn fixture(target: Target) -> Vec<u8> {
    let mut b = vec![0; 0x600];
    b[..2].copy_from_slice(b"MZ");
    w32(&mut b, 0x3c, 0x80);
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    let (machine, magic) = target.headers();
    w16(&mut b, 0x84, machine);
    w16(&mut b, 0x86, 1);
    w16(&mut b, 0x96, 2);
    let opt = 0x98;
    let (sz, dirs) = if target == Target::X64 {
        (0xf0, 112)
    } else {
        (0xe0, 96)
    };
    w16(&mut b, 0x94, sz);
    w16(&mut b, opt, magic);
    w32(&mut b, opt + 32, 0x1000);
    w32(&mut b, opt + 36, 0x200);
    w32(&mut b, opt + 56, 0x2000);
    w32(&mut b, opt + 8, 0x400);
    w32(&mut b, opt + 60, 0x200);
    w16(&mut b, opt + 40, 1);
    w16(&mut b, opt + 68, 1);
    w32(&mut b, opt + dirs - 4, 16);
    w32(&mut b, opt + dirs + 16, 0x1000);
    w32(&mut b, opt + dirs + 20, 0x3bc);
    let sec = opt + sz as usize;
    b[sec..sec + 8].copy_from_slice(b".rsrc\0\0\0");
    w32(&mut b, sec + 8, 0x3bc);
    w32(&mut b, sec + 12, 0x1000);
    w32(&mut b, sec + 16, 0x400);
    w32(&mut b, sec + 20, 0x200);
    w32(&mut b, sec + 36, 0x40000040);
    for (off, id, value) in [
        (0x200, 16, 0x80000018),
        (0x218, 1, 0x80000030),
        (0x230, 0, 0x48),
    ] {
        w16(&mut b, off + 14, 1);
        w32(&mut b, off + 16, id);
        w32(&mut b, off + 20, value);
    }
    w32(&mut b, 0x248, 0x1058);
    w32(&mut b, 0x24c, 868);
    b[0x258..0x5bc].copy_from_slice(&pe::expected_version());
    b
}
#[test]
fn data_image_audit_rejects_dll_code_directories_machine_and_inventory_mutations() {
    assert_eq!(pe::expected_version().len(), 868);
    for target in [Target::X64, Target::X86] {
        let b = fixture(target);
        let audit = pe::audit(&b, target).unwrap();
        assert_eq!(
            (audit.resource_offset, audit.version_offset),
            (0x200, 0x258)
        );
        assert!(pe::audit(
            &b,
            if target == Target::X64 {
                Target::X86
            } else {
                Target::X64
            }
        )
        .is_err());
        for len in [0, 63, 128, 256, 511, 512, 0x258, 0x5bb, 0x5bc] {
            assert!(
                pe::audit(&b[..len], target).is_err(),
                "accepted truncation {len}"
            );
        }
        for (o, v) in [
            (0x3c, u32::MAX),
            (0x98 + 4, 1),
            (0x98 + 8, 0),
            (0x98 + 12, 1),
            (0x98 + 16, 1),
            (0x98 + 20, 1),
            (audit.directory_offset - 4, 15),
            (audit.directory_offset + 16, 0),
            (audit.directory_offset + 20, u32::MAX),
            (0x210, 15),
            (0x214, 0x80000000),
            (0x228, 2),
            (0x22c, 0x80000018),
            (0x240, 0x409),
            (0x244, 0x80000048),
            (0x248, u32::MAX),
            (0x24c, 867),
            (0x250, 1200),
            (0x254, 1),
        ] {
            let mut bad = b.clone();
            w32(&mut bad, o, v);
            assert!(pe::audit(&bad, target).is_err(), "accepted {o:#x}={v:#x}");
        }
        for i in 0..16 {
            if i == 2 {
                continue;
            }
            for half in [0, 4] {
                let mut bad = b.clone();
                w32(&mut bad, audit.directory_offset + i * 8 + half, 1);
                assert!(
                    pe::audit(&bad, target).is_err(),
                    "accepted directory {i} half {half}"
                );
            }
        }
        for (o, v) in [
            (0x96, 0x2002),
            (0x96, 0),
            (0x86, 0),
            (0x98, 0),
            (0x98 + 68, 2),
            (0x20c, 1),
            (0x20e, 2),
            (0x224, 1),
            (0x226, 2),
            (0x23c, 1),
            (0x23e, 2),
        ] {
            let mut bad = b.clone();
            w16(&mut bad, o, v);
            assert!(pe::audit(&bad, target).is_err(), "accepted WORD {o:#x}");
        }
        let sec = 0x98 + if target == Target::X64 { 0xf0 } else { 0xe0 };
        for flag in [0x20, 0x20000000, 0x80] {
            let mut bad = b.clone();
            w32(&mut bad, sec + 36, 0x40000040 | flag);
            assert!(pe::audit(&bad, target).is_err());
        }
        for i in 0..868 {
            let mut bad = b.clone();
            bad[audit.version_offset + i] ^= 1;
            assert!(
                pe::audit(&bad, target).is_err(),
                "accepted version byte {i}"
            );
        }
        pe::marker(&b, false).unwrap();
        assert!(pe::marker(&b, true).is_err());
        let mut builtin = b.clone();
        builtin[64..80].copy_from_slice(b"Wine builtin DLL");
        pe::marker(&builtin, true).unwrap();
        assert!(pe::marker(&builtin, false).is_err());
    }
}
#[test]
fn exact_protocol_rejects_missing_duplicate_trailing_and_changed_observations() {
    for target in [Target::X64, Target::X86] {
        for expected in [
            trace::loads(target),
            trace::reject_builtin(target),
            trace::ordinary_resources(target),
            trace::language_control(target),
            trace::resources(target, trace::Kind::Positive),
            trace::resources(target, trace::Kind::Altered),
            trace::resources(target, trace::Kind::Absent),
            trace::missing(),
        ] {
            trace::exact(&expected, &expected).unwrap();
            assert!(trace::exact(&expected, expected.trim_end()).is_err());
            assert!(trace::exact(&expected, &format!("{expected}unexpected\n")).is_err());
            assert!(trace::exact(&expected, &format!("{expected}{expected}")).is_err());
            let lines = expected.split_inclusive('\n').collect::<Vec<_>>();
            for i in 0..lines.len() {
                let mut bad = lines.clone();
                bad.remove(i);
                assert!(
                    trace::exact(&expected, &bad.concat()).is_err(),
                    "accepted missing row {i}"
                );
                let mut bad = lines.clone();
                bad[i] = "mutated\n";
                assert!(
                    trace::exact(&expected, &bad.concat()).is_err(),
                    "accepted changed row {i}"
                );
            }
        }
    }
    let reference =
        version_resource::parse_trace(&trace::version_rows(trace::Kind::Positive)).unwrap();
    for kind in [trace::Kind::Absent, trace::Kind::Altered] {
        let other = version_resource::parse_trace(&trace::version_rows(kind)).unwrap();
        assert!(version_resource::compare(&reference, &other).is_err());
    }
    for row in ["id=i0001", "lang=0000", "len=868", "data="] {
        let bad = trace::version_rows(trace::Kind::Positive).replace(row, "corrupt=");
        assert!(version_resource::parse_trace(&bad).is_err());
    }
    assert!(trace::stderr(
        "datafile source: C:\\wrong.dll\n",
        Target::X64.builtin(),
        "--resources"
    )
    .is_err());
    assert!(trace::stderr(
        "datafile source: C:\\windows\\system32\\vga.dll\nextra\n",
        Target::X64.builtin(),
        "--resources"
    )
    .is_err());
    assert!(trace::stderr("unhandled failure\n", "irrelevant", "--missing").is_err());
}
#[test]
fn each_repeat_retained_and_reload_trace_requires_identity_and_full_leaf() -> Result<()> {
    for target in [Target::X64, Target::X86] {
        let expected = trace::loads(target);
        assert_eq!(
            expected
                .lines()
                .filter(|s| s.starts_with("identity "))
                .count(),
            8
        );
        for phase in ["first", "repeat", "retained", "reload"] {
            let leaf = format!(
                "handle phase={phase} len=868 data={}",
                trace::hex(&pe::expected_version())
            );
            assert_eq!(expected.lines().filter(|s| *s == leaf).count(), 2);
            assert!(trace::exact(
                &expected,
                &expected.replace(&leaf, "wrong resource-bearing handle")
            )
            .is_err());
        }
        for stage in ["repeat", "reload"] {
            let failure = trace::substituted(target, stage)?;
            assert!(!failure.contains("complete"));
            assert!(trace::exact(&expected, &failure).is_err());
        }
        let mut bad_os = fixture(target);
        w16(&mut bad_os, 0x98 + 40, 6);
        assert!(pe::audit(&bad_os, target)
            .unwrap_err()
            .contains("OS version"));
    }
    Ok(())
}
#[test]
fn architecture_options_paths_and_import_validation_fail_closed() {
    assert_eq!(Target::parse(None, None).unwrap(), Target::X64);
    assert_eq!(
        Target::parse(Some(OsStr::new("i686-pc-windows-gnu")), None).unwrap(),
        Target::X86
    );
    for s in ["", "bogus", "x86_64-unknown-linux-gnu"] {
        assert!(Target::parse(Some(OsStr::new(s)), None).is_err());
    }
    for s in ["", "0", "1"] {
        assert!(Target::parse(None, Some(OsStr::new(s))).is_err());
    }
    assert_eq!(Target::X64.candidate(), "target/vga-runtime/vga.dll");
    assert_eq!(Target::X86.candidate(), "target/vga-runtime/i686/vga.dll");
    for path in ["relative.dll", "/bad\n.dll", "/bad\\x.dll"] {
        assert!(windows_path(Path::new(path)).is_err());
    }
    let imports = " DLL Name: KERNEL32.dll\n DLL Name: VERSION.dll\n";
    import_audit(imports).unwrap();
    for bad in [
        String::new(),
        "DLL Name: KERNEL32.dll\n".into(),
        format!("{imports}DLL Name: VGA.DLL\n"),
    ] {
        assert!(import_audit(&bad).is_err());
    }
}
#[test]
fn sandbox_commands_clear_environment_and_confine_all_writes() {
    let root = Path::new("/repo");
    let mut s = Session::new(root, root.join("target/work"));
    s.active = false;
    let c = s.command("/usr/bin/wine", "45s");
    let args = c.get_args().collect::<Vec<_>>();
    assert_eq!(c.get_program(), "/usr/bin/timeout");
    for arg in [
        "--kill-after=3s",
        "/usr/bin/bwrap",
        "--die-with-parent",
        "--unshare-user",
        "--disable-userns",
        "--unshare-net",
        "--cap-drop",
    ] {
        assert!(args.contains(&OsStr::new(arg)), "missing {arg}");
    }
    for mount in [
        ["--ro-bind", "/", "/"],
        ["--bind", "/repo/target", "/repo/target"],
        ["--bind", "/repo/target/work/tmp", "/tmp"],
        ["--bind", "/repo/target/work/dev/shm", "/dev/shm"],
        ["--ro-bind", "/repo/target/work/run", "/run"],
        ["--ro-bind", "/repo/target/work/dev", "/dev"],
    ] {
        assert!(args.windows(3).any(|a| a == mount));
    }
    assert!(format!("{c:?}").contains("env -i"));
    let vars = c.get_envs().collect::<Vec<_>>();
    for (key, value) in [
        ("PWD", "/repo"),
        ("WINEDLLOVERRIDES", "vga=n"),
        ("WINESERVER", "/usr/bin/wineserver"),
        ("WINEPREFIX", "/repo/target/work/prefix"),
        (
            "CARGO_HOME",
            "/repo/target/version-runtime-live-runner/cargo-home",
        ),
    ] {
        assert!(vars.contains(&(OsStr::new(key), Some(OsStr::new(value)))));
    }
    for key in [
        "LD_PRELOAD",
        "LD_LIBRARY_PATH",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        assert!(!vars.iter().any(|(k, _)| *k == key));
    }
}
#[test]
fn sandbox_overlays_are_read_only_and_follow_the_base_mounts() {
    let root = Path::new("/repo");
    let mut s = Session::new(root, root.join("target/work"));
    s.active = false;
    s.overlays.push((
        root.join("target/work/candidate.dll"),
        PathBuf::from("/usr/lib/wine/apisetschema.dll"),
    ));
    let c = s.command("/usr/bin/wine", "45s");
    let args = c.get_args().collect::<Vec<_>>();
    let overlay = args
        .windows(3)
        .position(|a| {
            a == [
                "--ro-bind",
                "/repo/target/work/candidate.dll",
                "/usr/lib/wine/apisetschema.dll",
            ]
        })
        .unwrap();
    let base = args
        .windows(3)
        .position(|a| a == ["--bind", "/repo/target/work/dev/shm", "/dev/shm"])
        .unwrap();
    assert!(overlay > base);
    for (source, destination) in [
        ("/outside.dll", "/usr/lib/wine/apisetschema.dll"),
        (
            "/repo/target/../outside.dll",
            "/usr/lib/wine/apisetschema.dll",
        ),
        ("/repo/target/in.dll", "relative.dll"),
        ("/repo/target/in.dll", "/repo/target/out.dll"),
        ("/repo/target/in.dll", "/usr/lib/../outside.dll"),
    ] {
        s.overlays = vec![(source.into(), destination.into())];
        assert!(std::panic::catch_unwind(|| s.command("/usr/bin/wine", "45s")).is_err());
    }
}
#[test]
fn repeated_cleanup_keeps_distinct_kill_and_wait_logs() -> Result<()> {
    let root = root()?;
    let work = fresh(&root, "repeated-cleanup")?;
    let mut s = Session::new(&root, work.clone());
    s.server = "/bin/true";
    for prefix in ["shutdown", "shutdown-1", "shutdown-2"] {
        s.active = true;
        s.finish()?;
        assert!(!s.active);
        for (suffix, arg) in [("kill", "-k"), ("wait", "-w")] {
            let label = format!("{prefix}-{suffix}");
            assert!(text(&work.join(format!("{label}.invocation.txt")))?.contains(arg));
            assert!(text(&work.join(format!("{label}.status")))?.contains("exit status: 0"));
        }
    }
    Ok(())
}
#[test]
fn cleanup_attempts_kill_and_wait_after_failures_and_on_drop() -> Result<()> {
    let root = root()?;
    for drop_path in [false, true] {
        let work = fresh(
            &root,
            if drop_path {
                "drop-cleanup-fixture"
            } else {
                "error-cleanup-fixture"
            },
        )?;
        let mut s = Session::new(&root, work.clone());
        // Simulate a failing server without starting Wine or depending on a prefix.
        s.server = if drop_path { "/bin/true" } else { "/bin/false" };
        assert!(checked(&mut s.command("/bin/false", "10s"), &work, "failed-body").is_err());
        if drop_path {
            drop(s);
        } else {
            assert!(s.finish().is_err());
        }
        for (label, arg) in [("shutdown-kill", "-k"), ("shutdown-wait", "-w")] {
            assert!(text(&work.join(format!("{label}.invocation.txt")))?.contains(arg));
            assert!(
                text(&work.join(format!("{label}.status")))?.contains(if drop_path {
                    "exit status: 0"
                } else {
                    "exit status: 1"
                })
            );
        }
    }
    Ok(())
}
#[test]
fn cleanup_executes_both_commands_despite_all_logging_opens_failing() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = root()?;
    for drop_path in [false, true] {
        let work = fresh(&root, "unwritable-cleanup-logs")?;
        let mock = work.join("mock-server");
        write_new(&mock, b"#!/usr/bin/python3\nimport pathlib, sys\nassert sys.argv[1:] in (['-k'], ['-w'])\nname = 'kill-proof' if sys.argv[1] == '-k' else 'wait-proof'\npathlib.Path(__file__).with_name(name).write_text(sys.argv[1])\nsys.exit(42 if sys.argv[1] == '-k' else 0)\n")?;
        fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        for label in ["shutdown-kill", "shutdown-wait"] {
            for ext in ["invocation.txt", "stdout", "stderr", "status"] {
                fs::create_dir(work.join(format!("{label}.{ext}"))).map_err(|e| e.to_string())?;
            }
        }
        let mut session = Session::new(&root, work.clone());
        session.server = mock.to_str().ok_or("mock path encoding")?;
        if drop_path {
            drop(session);
        } else {
            let error = session.finish().unwrap_err();
            assert!(!session.active);
            assert!(
                error.contains("shutdown-kill")
                    && error.contains("shutdown-wait")
                    && error.contains("42"),
                "{error}"
            );
        }
        // Proof is written by the substituted executable, not by the logger.
        assert_eq!(text(&work.join("kill-proof"))?, "-k");
        assert_eq!(text(&work.join("wait-proof"))?, "-w");
    }
    Ok(())
}
#[test]
fn build_sandbox_supports_nested_bwrap_without_unconfined_fallback() -> Result<()> {
    let root = root()?;
    let work = fresh(&root, "nested-build-confinement")?;
    checked(
        sandbox::bounded_build(&root, &work, OsStr::new("/usr/bin/bwrap"), "10s").args([
            "--die-with-parent",
            "--new-session",
            "--unshare-user",
            "--disable-userns",
            "--unshare-pid",
            "--unshare-net",
            "--cap-drop",
            "ALL",
            "--ro-bind",
            "/",
            "/",
            "--proc",
            "/proc",
            "--",
            "/bin/true",
        ]),
        &work,
        "nested-bwrap",
    )
}
#[test]
fn actual_sandbox_mounts_environment_and_network_are_isolated() -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    if let Some(work) = env::var_os("VGA_SANDBOX_CHILD") {
        let work = PathBuf::from(work);
        let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap();
        for path in ["/", "/run", "/dev"] {
            let fields = mounts
                .lines()
                .map(|l| l.split_whitespace().collect::<Vec<_>>())
                .filter(|f| Path::new(path).starts_with(f[4]))
                .max_by_key(|f| f[4].len())
                .unwrap();
            assert!(
                fields[5].split(',').any(|v| v == "ro"),
                "{path}: {fields:?}"
            );
        }
        assert!(fs::read_dir("/run").unwrap().next().is_none());
        for (visible, backing) in [
            ("/run", work.join("run")),
            ("/tmp", work.join("tmp")),
            ("/dev/shm", work.join("dev/shm")),
        ] {
            let a = fs::metadata(visible).unwrap();
            let b = fs::metadata(backing).unwrap();
            assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        }
        write_new(Path::new("/tmp/proof"), b"target-backed")?;
        write_new(Path::new("/dev/shm/proof"), b"target-backed")?;
        assert_eq!(
            env::var_os("PWD"),
            Some(env::current_dir().unwrap().into_os_string())
        );
        for key in [
            "DISPLAY",
            "LD_PRELOAD",
            "LD_AUDIT",
            "LD_LIBRARY_PATH",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            assert!(env::var_os(key).is_none());
        }
        assert_ne!(
            fs::read_link("/proc/self/ns/net").unwrap(),
            PathBuf::from(env::var_os("VGA_HOST_NETNS").unwrap())
        );
        return Ok(());
    }
    let root = root()?;
    let work = fresh(&root, "confinement")?;
    checked(
        bounded(&root, &work, env::current_exe().unwrap().as_os_str(), "10s")
            .args([
                "--exact",
                "host::actual_sandbox_mounts_environment_and_network_are_isolated",
                "--nocapture",
            ])
            .env("VGA_SANDBOX_CHILD", &work)
            .env(
                "VGA_HOST_NETNS",
                fs::read_link("/proc/self/ns/net").unwrap(),
            ),
        &work,
        "sandbox-proof",
    )?;
    assert_eq!(fs::read(work.join("tmp/proof")).unwrap(), b"target-backed");
    assert_eq!(
        fs::read(work.join("dev/shm/proof")).unwrap(),
        b"target-backed"
    );
    Ok(())
}
#[test]
fn source_cache_is_read_at_runtime_and_missing_or_changed_files_fail_closed() -> Result<()> {
    let root = root()?;
    let fixture = fresh(&root, "source-fixture")?;
    let cache = fixture.join("cache");
    fs::create_dir(&cache).map_err(|e| e.to_string())?;
    let missing = fresh(&root, "missing-source")?;
    let error = source_audit_at(&cache, &root, &missing).unwrap_err();
    assert!(
        error.contains("dlls/vga/Makefile.in")
            && error.contains(PIN)
            && error.contains("individually"),
        "{error}"
    );
    fs::create_dir_all(cache.join("dlls/vga")).map_err(|e| e.to_string())?;
    fs::write(cache.join("dlls/vga/Makefile.in"), MAKEFILE).map_err(|e| e.to_string())?;
    let incomplete = fresh(&root, "incomplete-source")?;
    let error = source_audit_at(&cache, &root, &incomplete).unwrap_err();
    assert!(
        error.contains("include/common.ver") && error.contains(PIN),
        "{error}"
    );
    // Re-read the same on-disk file: compile-time snapshots or a successful
    // earlier hash must not mask a subsequently altered Makefile.
    fs::write(
        cache.join("dlls/vga/Makefile.in"),
        format!("{MAKEFILE}# altered\n"),
    )
    .map_err(|e| e.to_string())?;
    let changed = fresh(&root, "changed-source")?;
    let error = source_audit_at(&cache, &root, &changed).unwrap_err();
    assert!(
        error.contains("dlls/vga/Makefile.in") && error.contains(PIN),
        "{error}"
    );
    Ok(())
}
#[test]
fn builder_is_architecture_specific_bounded_offline_and_cannot_reuse_stale_output() -> Result<()> {
    let fake_root = Path::new("/repo");
    let work = Path::new("/repo/target/work");
    for target in [Target::X64, Target::X86] {
        let c = paired::build_command(fake_root, work, Path::new("/tools/bin/cargo"), target)?;
        let args = c.get_args().collect::<Vec<_>>();
        for arg in ["--locked", "--offline", "vga-dll"] {
            assert!(args.contains(&OsStr::new(arg)));
        }
        assert!(!args.contains(&OsStr::new("--build-std")));
        assert!(!args.contains(&OsStr::new("--disable-userns")));
        assert!(args.windows(2).any(|x| x == ["--proc", "/proc"]));
        let proc_at = args.iter().position(|a| *a == "--proc").unwrap();
        let root_bind_at = args
            .windows(3)
            .position(|x| x == ["--ro-bind", "/", "/"])
            .unwrap();
        assert!(proc_at > root_bind_at);
        assert!(args.contains(&OsStr::new("--unshare-pid")));
        for required in [
            "/usr/bin/bwrap",
            "--unshare-user",
            "--unshare-net",
            "--cap-drop",
        ] {
            assert!(args.contains(&OsStr::new(required)));
        }
        assert!(format!("{c:?}").contains("env -i"));
        assert_eq!(
            args.contains(&OsStr::new("--target")),
            target == Target::X86
        );
        assert!(args
            .windows(3)
            .any(|x| x == ["--bind", "/repo/target", "/repo/target"]));
        assert!(c
            .get_envs()
            .any(|(k, v)| k == "RUSTC" && v == Some(OsStr::new("/tools/bin/rustc"))));
    }
    assert!(paired::build_command(fake_root, work, Path::new("cargo"), Target::X64).is_err());
    let root = root()?;
    let work = fresh(&root, "stale-build-fixture")?;
    let fixture_root = work.join("fixture");
    fs::create_dir(&fixture_root).map_err(|e| e.to_string())?;
    fs::create_dir(fixture_root.join("target")).map_err(|e| e.to_string())?;
    let output = paired::archive_previous(&fixture_root, &work, Target::X64)?;
    write_new(&output, b"stale output must not be accepted")?;
    let returned = paired::archive_previous(&fixture_root, &work, Target::X64)?;
    assert_eq!(output, returned);
    assert!(!output.exists());
    assert_eq!(
        fs::read(work.join("pre-build-vga.dll")).unwrap(),
        b"stale output must not be accepted"
    );
    std::os::unix::fs::symlink(work.join("pre-build-vga.dll"), &output)
        .map_err(|e| e.to_string())?;
    assert!(paired::archive_previous(&fixture_root, &work, Target::X64).is_err());
    Ok(())
}
#[test]
#[ignore = "host-only installed Wine images and cached pinned sources; does not execute Wine"]
fn installed_images_and_cached_source_baseline() -> Result<()> {
    let root = root()?;
    let work = fresh(&root, "host-baseline")?;
    source_audit(&root, &work)?;
    for target in [Target::X64, Target::X86] {
        let b = fs::read(target.installed()).map_err(|e| e.to_string())?;
        pe::audit(&b, target)?;
        pe::marker(&b, true)?;
    }
    eprintln!("host baseline artifacts: {}", work.display());
    Ok(())
}
