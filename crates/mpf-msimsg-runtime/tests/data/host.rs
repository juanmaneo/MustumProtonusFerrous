use super::*;

fn w16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}
fn w32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
fn fixture(target: Target) -> Vec<u8> {
    let mut b = vec![0; 0x400];
    b[..2].copy_from_slice(b"MZ");
    w32(&mut b, 0x3c, 0x80);
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    let (machine, magic) = target.headers();
    w16(&mut b, 0x84, machine);
    w16(&mut b, 0x86, 1);
    w16(&mut b, 0x96, 0x2002);
    let (sz, dirs) = if target == Target::X64 {
        (0xf0, 112)
    } else {
        (0xe0, 96)
    };
    let o = 0x98;
    w16(&mut b, 0x94, sz);
    w16(&mut b, o, magic);
    for (off, value) in [
        (8, 0x200),
        (32, 0x1000),
        (36, 0x200),
        (56, 0x2000),
        (60, 0x200),
        (dirs - 4, 16),
        (dirs + 16, 0x1000),
        (dirs + 20, 0x164),
    ] {
        w32(&mut b, o + off, value);
    }
    for (off, value) in [(40, 4), (48, 6), (68, 3)] {
        w16(&mut b, o + off, value);
    }
    let sec = o + sz as usize;
    b[sec..sec + 8].copy_from_slice(b".rsrc\0\0\0");
    for (off, value) in [
        (8, 0x164),
        (12, 0x1000),
        (16, 0x200),
        (20, 0x200),
        (36, 0x40000040),
    ] {
        w32(&mut b, sec + off, value);
    }
    for (off, id, value) in [
        (0x200, 10, 0x80000018),
        (0x218, 1703, 0x80000030),
        (0x230, 0x0409, 0x48),
    ] {
        w16(&mut b, off + 14, 1);
        w32(&mut b, off + 16, id);
        w32(&mut b, off + 20, value);
    }
    w32(&mut b, 0x248, 0x1058);
    w32(&mut b, 0x24c, 268);
    b[0x258..0x364].copy_from_slice(&pe::payload());
    b
}
#[test]
fn pe_payload_every_byte_and_every_truncation_fail_closed() -> Result<()> {
    assert_eq!(pe::payload().len(), 268);
    assert_eq!(&pe::payload()[264..], &[0, 0, 0, 0]);
    let work = fresh(&root()?, "payload-mutations")?;
    let mut mutations = 0;
    for target in [Target::X64, Target::X86] {
        let b = fixture(target);
        let a = pe::audit(&b, target)?;
        assert_eq!(
            (a.resource_offset, a.payload_offset, a.language_offset),
            (0x200, 0x258, 0x240)
        );
        for len in 0..b.len() {
            assert!(
                pe::audit(&b[..len], target).is_err(),
                "accepted truncation {len}"
            );
            mutations += 1;
        }
        for i in 0..268 {
            let mut bad = b.clone();
            bad[a.payload_offset + i] ^= 1;
            assert!(
                pe::audit(&bad, target).is_err(),
                "accepted payload byte {i}"
            );
            mutations += 1;
        }
        let mut ansi = b.clone();
        ansi[0x258..0x2dc].copy_from_slice(pe::MESSAGE.as_bytes());
        w32(&mut ansi, 0x24c, 134);
        assert!(pe::audit(&ansi, target).is_err());
        mutations += 1;
    }
    write_new(&work.join("counts.txt"), format!("{mutations} rejected cases: 2048 truncations, 536 byte mutations, 2 old-ANSI controls; both architectures\n"))
}
#[test]
fn pe_headers_directories_imports_and_full_inventory_are_not_optional() -> Result<()> {
    let work = fresh(&root()?, "header-mutations")?;
    let mut rejected = 0;
    for target in [Target::X64, Target::X86] {
        let b = fixture(target);
        let a = pe::audit(&b, target)?;
        let sec = 0x98 + if target == Target::X64 { 0xf0 } else { 0xe0 };
        for (o, value) in [
            (0x3c, u32::MAX),
            (0x98 + 4, 1),
            (0x98 + 8, 0),
            (0x98 + 12, 1),
            (0x98 + 16, 1),
            (0x98 + 20, 1),
            (0x98 + 32, 0),
            (0x98 + 36, 3),
            (0x98 + 56, 0x1000),
            (0x98 + 60, 0x80),
            (a.directory_offset - 4, 15),
            (a.directory_offset + 16, 0),
            (a.directory_offset + 20, u32::MAX),
            (sec + 8, u32::MAX),
            (sec + 12, 0x1800),
            (sec + 16, 0x1000),
            (sec + 20, 0),
            (0x210, 16),
            (0x214, 0x80000000),
            (0x228, 1704),
            (0x22c, 0x80000018),
            (0x240, 0),
            (0x240, 0x410),
            (0x244, 0x80000048),
            (0x248, u32::MAX),
            (0x24c, 266),
            (0x24c, 270),
            (0x250, 1200),
            (0x254, 1),
        ] {
            let mut bad = b.clone();
            w32(&mut bad, o, value);
            assert!(
                pe::audit(&bad, target).is_err(),
                "accepted {o:#x}={value:#x}"
            );
            rejected += 1;
        }
        for (o, value) in [
            (0x84, 0),
            (0x86, 0),
            (0x94, 0),
            (0x96, 2),
            (0x96, 0x2000),
            (0x98, 0),
            (0x98 + 40, 1),
            (0x98 + 42, 1),
            (0x98 + 48, 4),
            (0x98 + 50, 1),
            (0x98 + 68, 1),
            (0x20c, 1),
            (0x20e, 2),
            (0x224, 1),
            (0x226, 2),
            (0x23c, 1),
            (0x23e, 2),
        ] {
            let mut bad = b.clone();
            w16(&mut bad, o, value);
            assert!(pe::audit(&bad, target).is_err(), "accepted WORD {o:#x}");
            rejected += 1;
        }
        for flag in [0x20, 0x80, 0x20000000] {
            let mut bad = b.clone();
            w32(&mut bad, sec + 36, 0x40000040 | flag);
            assert!(pe::audit(&bad, target).is_err());
            rejected += 1;
        }
        for i in 0..16 {
            if i == 2 {
                continue;
            }
            for half in [0, 4] {
                let mut bad = b.clone();
                w32(&mut bad, a.directory_offset + i * 8 + half, 1);
                assert!(pe::audit(&bad, target).is_err());
                rejected += 1;
            }
        }
        let mut empty_imports = b.clone();
        w32(&mut empty_imports, a.directory_offset + 8, 0x1180);
        w32(&mut empty_imports, a.directory_offset + 12, 24);
        pe::audit(&empty_imports, target)?;
        for i in 0..24 {
            let mut bad = empty_imports.clone();
            bad[0x380 + i] = 1;
            assert!(pe::audit(&bad, target).is_err());
            rejected += 1;
        }
        pe::marker(&b, false)?;
        assert!(pe::marker(&b, true).is_err());
        let mut marked = b.clone();
        marked[64..80].copy_from_slice(b"Wine builtin DLL");
        pe::marker(&marked, true)?;
        assert!(pe::marker(&marked, false).is_err());
        assert!(pe::audit(
            &b,
            if target == Target::X64 {
                Target::X86
            } else {
                Target::X64
            }
        )
        .is_err());
        rejected += 1;
    }
    write_new(&work.join("counts.txt"), format!("{rejected} rejected header/directory/import/inventory cases; empty imported-DLL inventory accepted on both architectures\n"))
}
#[test]
fn exact_traces_require_every_identity_phase_error_and_payload_byte() -> Result<()> {
    let work = fresh(&root()?, "trace-mutations")?;
    let mut rejected = 0;
    for target in [Target::X64, Target::X86] {
        let expected = [
            trace::loads(target),
            trace::resources(target, trace::Kind::Positive, true),
            trace::resources(target, trace::Kind::Positive, false),
            trace::resources(target, trace::Kind::Absent, false),
            trace::resources(target, trace::Kind::Altered, false),
            trace::language_control(target),
            trace::missing(),
            trace::reject_builtin(target),
        ];
        for s in expected {
            trace::exact(&s, &s)?;
            let rows = s.split_inclusive('\n').collect::<Vec<_>>();
            for i in 0..rows.len() {
                let missing = rows
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, r)| *r)
                    .collect::<String>();
                assert!(trace::exact(&s, &missing).is_err());
                rejected += 1;
                let mut duplicate = rows.clone();
                duplicate.insert(i, rows[i]);
                assert!(trace::exact(&s, &duplicate.concat()).is_err());
                rejected += 1;
                let mut changed = rows.clone();
                changed[i] = "corrupt=1\n";
                assert!(trace::exact(&s, &changed.concat()).is_err());
                rejected += 1;
                if let Some((prefix, data)) = rows[i].split_once("data=") {
                    for at in 0..data.trim_end().len() {
                        let mut bad = data.as_bytes().to_vec();
                        bad[at] = if bad[at] == b'0' { b'1' } else { b'0' };
                        let row = format!("{prefix}data={}", String::from_utf8(bad).unwrap());
                        let mut changed = rows.clone();
                        changed[i] = &row;
                        assert!(trace::exact(&s, &changed.concat()).is_err());
                        rejected += 1;
                    }
                }
            }
            for trailing in ["extra\n", "\n", "complete\n"] {
                assert!(trace::exact(&s, &format!("{s}{trailing}")).is_err());
                rejected += 1;
            }
            assert!(trace::exact(&s, s.trim_end()).is_err());
            rejected += 1;
        }
        for ordinary in [true, false] {
            for stage in ["repeat", "reload"] {
                let partial = trace::substituted(target, ordinary, stage)?;
                assert!(trace::exact(&trace::load_mode(target, ordinary), &partial).is_err());
                rejected += 1;
            }
        }
    }
    assert!(trace::substituted(Target::X64, true, "unknown").is_err());
    write_new(&work.join("counts.txt"), format!("{rejected} rejected exact-protocol mutations, including every hex payload position on every observed handle/inventory row\n"))
}
#[test]
fn target_options_paths_and_probe_imports_fail_closed() -> Result<()> {
    assert_eq!(Target::parse(None, None)?, Target::X64);
    for t in [Target::X64, Target::X86] {
        assert_eq!(Target::parse(Some(OsStr::new(t.triple())), None)?, t);
    }
    for value in ["", "i686", "aarch64-pc-windows-msvc", "--build-std"] {
        assert!(Target::parse(Some(OsStr::new(value)), None).is_err());
    }
    assert!(Target::parse(None, Some(OsStr::new(""))).is_err());
    assert_eq!(
        windows_path(Path::new("/repo/target/a.dll"))?,
        "Z:\\repo\\target\\a.dll"
    );
    for path in [
        "relative",
        "/repo/evil\n.dll",
        "/repo/é.dll",
        "/repo/evil\\.dll",
    ] {
        assert!(windows_path(Path::new(path)).is_err());
    }
    let imports = " DLL Name: KERNEL32.dll\n DLL Name: VERSION.dll\n";
    import_audit(imports)?;
    for bad in [
        "DLL Name: kernel32.dll\n".to_string(),
        format!("{imports} DLL Name: MSIMSG.dll\n"),
    ] {
        assert!(import_audit(&bad).is_err());
    }
    Ok(())
}
#[test]
fn named_sandbox_preserves_vga_default_and_builder_capability_is_explicit() -> Result<()> {
    let root = Path::new("/repo");
    let work = root.join("target/work");
    let mut default = Session::new(root, work.clone());
    default.active = false;
    let mut named = Session::named(root, work.clone(), "msimsg");
    named.active = false;
    for (s, module) in [(&default, "vga=n"), (&named, "msimsg=n")] {
        let c = s.command("/usr/bin/wine", "45s");
        let args = c.get_args().collect::<Vec<_>>();
        assert!(format!("{c:?}").contains("env -i"));
        for arg in [
            "/usr/bin/bwrap",
            "--unshare-user",
            "--disable-userns",
            "--unshare-net",
            "--cap-drop",
            "--die-with-parent",
        ] {
            assert!(args.contains(&OsStr::new(arg)));
        }
        for mount in [
            ["--ro-bind", "/", "/"],
            ["--bind", "/repo/target", "/repo/target"],
            ["--bind", "/repo/target/work/tmp", "/tmp"],
            ["--ro-bind", "/repo/target/work/run", "/run"],
            ["--ro-bind", "/repo/target/work/dev", "/dev"],
            ["--bind", "/repo/target/work/dev/shm", "/dev/shm"],
        ] {
            assert!(args.windows(3).any(|a| a == mount));
        }
        assert!(c
            .get_envs()
            .any(|(k, v)| k == "WINEDLLOVERRIDES" && v == Some(OsStr::new(module))));
    }
    named.native = false;
    assert!(named
        .command("/usr/bin/wine", "10s")
        .get_envs()
        .any(|(k, v)| k == "WINEDLLOVERRIDES" && v == Some(OsStr::new("msimsg=b"))));
    for target in [Target::X64, Target::X86] {
        let c = paired::build_command(root, &work, Path::new("/tools/bin/cargo"), target)?;
        let args = c.get_args().collect::<Vec<_>>();
        for arg in ["--locked", "--offline", "msimsg-dll", "--unshare-pid"] {
            assert!(args.contains(&OsStr::new(arg)));
        }
        assert!(args.windows(2).any(|a| a == ["--target", target.triple()]));
        assert!(args.windows(2).any(|a| a == ["--proc", "/proc"]));
        assert!(!args.contains(&OsStr::new("--disable-userns")));
        assert!(!args.contains(&OsStr::new("--build-std")));
        assert!(c
            .get_envs()
            .any(|(k, v)| k == "RUSTC" && v == Some(OsStr::new("/tools/bin/rustc"))));
    }
    assert!(paired::build_command(root, &work, Path::new("cargo"), Target::X64).is_err());
    for bad in ["../escape", "", "/absolute", "two/components", ".", ".."] {
        assert!(sandbox::fresh_in(root, bad, "label").is_err());
    }
    // Keep the old convenience API linked without creating artifacts outside this evidence parent.
    let _old_api: fn(&Path, &str) -> Result<PathBuf> = sandbox::fresh;
    Ok(())
}
#[test]
fn missing_changed_source_and_stale_builder_output_are_never_accepted() -> Result<()> {
    let root = root()?;
    let work = fresh(&root, "source-mutations")?;
    let cache = work.join("cache");
    fs::create_dir_all(cache.join("dlls/msimsg")).map_err(|e| e.to_string())?;
    let missing = fresh(&root, "source-missing")?;
    let error = source_audit_at(&cache, &root, &missing).unwrap_err();
    assert!(error.contains(PIN) && error.contains("Makefile.in"));
    fs::write(
        cache.join("dlls/msimsg/Makefile.in"),
        format!("{MAKEFILE}# changed\n"),
    )
    .map_err(|e| e.to_string())?;
    let changed = fresh(&root, "source-changed")?;
    let error = source_audit_at(&cache, &root, &changed).unwrap_err();
    assert!(error.contains(PIN) && error.contains("differs"));
    fs::write(cache.join("dlls/msimsg/Makefile.in"), MAKEFILE).map_err(|e| e.to_string())?;
    let incomplete = fresh(&root, "source-incomplete")?;
    let error = source_audit_at(&cache, &root, &incomplete).unwrap_err();
    assert!(error.contains("msimsg.rc") && error.contains(PIN));
    for target in [Target::X64, Target::X86] {
        let work = fresh(&root, "stale-builder")?;
        let fake_root = work.join("repo");
        fs::create_dir_all(fake_root.join("target")).map_err(|e| e.to_string())?;
        let output = paired::archive_previous(&fake_root, &work, target)?;
        write_new(&output, b"stale output")?;
        assert_eq!(paired::archive_previous(&fake_root, &work, target)?, output);
        assert!(!output.exists());
        assert_eq!(
            fs::read(work.join("pre-build-msimsg.dll")).unwrap(),
            b"stale output"
        );
        std::os::unix::fs::symlink(work.join("pre-build-msimsg.dll"), &output)
            .map_err(|e| e.to_string())?;
        assert!(paired::archive_previous(&fake_root, &work, target).is_err());
    }
    Ok(())
}
#[test]
fn named_cleanup_executes_kill_and_wait_even_if_all_log_opens_fail() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = root()?;
    for drop_path in [false, true] {
        let work = fresh(&root, "cleanup-logging-failure")?;
        let mock = work.join("mock-server");
        write_new(&mock, b"#!/usr/bin/python3\nimport os, pathlib, sys\nassert os.environ['WINEDLLOVERRIDES'] == 'msimsg=n'\nassert sys.argv[1:] in (['-k'], ['-w'])\npathlib.Path(__file__).with_name('kill-proof' if sys.argv[1] == '-k' else 'wait-proof').write_text(sys.argv[1])\nsys.exit(42 if sys.argv[1] == '-k' else 0)\n")?;
        fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        for label in ["shutdown-kill", "shutdown-wait"] {
            for ext in ["invocation.txt", "stdout", "stderr", "status"] {
                fs::create_dir(work.join(format!("{label}.{ext}"))).map_err(|e| e.to_string())?;
            }
        }
        let mut session = Session::named(&root, work.clone(), "msimsg");
        session.server = mock.to_str().ok_or("mock encoding")?;
        if drop_path {
            drop(session);
        } else {
            let error = session.finish().unwrap_err();
            assert!(!session.active);
            assert!(
                error.contains("shutdown-kill")
                    && error.contains("shutdown-wait")
                    && error.contains("42")
            );
        }
        assert_eq!(text(&work.join("kill-proof"))?, "-k");
        assert_eq!(text(&work.join("wait-proof"))?, "-w");
    }
    Ok(())
}
#[test]
#[ignore = "host-only installed Wine images and cached pinned source audit; no Wine execution"]
fn installed_images_and_cached_sources() -> Result<()> {
    let root = root()?;
    let work = fresh(&root, "installed-audit")?;
    source_audit_at(&root.join("target/wine"), &root, &work)?;
    for t in [Target::X64, Target::X86] {
        image_audit(
            &work,
            t.triple(),
            &fs::read(t.installed()).map_err(|e| e.to_string())?,
            t,
            true,
        )?;
    }
    Ok(())
}
