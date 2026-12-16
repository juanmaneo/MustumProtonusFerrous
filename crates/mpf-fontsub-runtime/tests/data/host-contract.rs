use super::*;

fn args(command: &Command) -> Vec<String> {
    command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn env_value<'a>(command: &'a Command, name: &str) -> Option<&'a OsStr> {
    command
        .get_envs()
        .find(|(key, _)| *key == OsStr::new(name))
        .and_then(|(_, value)| value)
}

#[test]
fn target_options_are_explicit() {
    assert_eq!(
        LiveOptions::parse(None, None).unwrap(),
        LiveOptions {
            target: Target::X86_64,
            build_std: false
        }
    );
    assert_eq!(
        LiveOptions::parse(
            Some(OsStr::new("i686-pc-windows-gnu")),
            Some(OsStr::new("1"))
        )
        .unwrap(),
        LiveOptions {
            target: Target::I686,
            build_std: true
        }
    );
    assert!(LiveOptions::parse(Some(OsStr::new("i686-pc-windows-gnu")), None).is_ok());
    for target in ["", "i386-pc-windows-gnu", "x86_64-pc-windows-msvc"] {
        assert!(LiveOptions::parse(Some(OsStr::new(target)), None).is_err());
    }
    for value in ["", "0", "true"] {
        assert!(LiveOptions::parse(None, Some(OsStr::new(value))).is_err());
    }
    assert!(LiveOptions::parse(None, Some(OsStr::new("1"))).is_err());
}

#[test]
fn every_row_is_required_independently_not_merely_equal() {
    for target in [Target::X86_64, Target::I686] {
        let trace = expected_trace(target);
        assert_eq!(trace.lines().count(), EXPECTED_OBSERVATIONS);
        verify_trace(&trace, target).unwrap();
        assert!(verify_trace("", target).is_err());
        assert!(verify_trace(&(trace.clone() + "extra\n"), target).is_err());
        assert!(verify_trace(trace.trim_end(), target).is_err());
        for (index, _) in trace.lines().enumerate() {
            let mut lines: Vec<_> = trace.lines().collect();
            lines.remove(index);
            assert!(
                verify_trace(&(lines.join("\n") + "\n"), target).is_err(),
                "missing row {index}"
            );
            let mut lines: Vec<_> = trace.lines().collect();
            lines.insert(index, "unexpected extra row");
            assert!(verify_trace(&(lines.join("\n") + "\n"), target).is_err());
            if index + 1 < lines.len() - 1 {
                let mut lines: Vec<_> = trace.lines().collect();
                lines.swap(index, index + 1);
                assert!(
                    verify_trace(&(lines.join("\n") + "\n"), target).is_err(),
                    "out of order at {index}"
                );
            }
        }
        for (from, to) in [
            ("result=1000", "result=0"),
            ("result=1005", "result=1000"),
            ("alloc=1", "alloc=0"),
            ("guards=1", "guards=0"),
            ("lengths=257", "lengths=0"),
            ("error=43504650", "error=00000000"),
            ("callback_before_dest=1", "callback_before_dest=0"),
            ("copy_before_lengths=1", "copy_before_lengths=0"),
            ("dest_before_copy=1", "dest_before_copy=0"),
            ("stack=1", "stack=0"),
        ] {
            let wrong = trace.replacen(from, to, 1);
            assert_ne!(trace, wrong);
            assert!(verify_trace(&wrong, target).is_err());
            let equal_but_wrong = ProbeTraces {
                main: wrong,
                unwind: expected_unwind_trace(false),
            };
            assert!(verify_traces(&equal_but_wrong, target, false).is_err());
        }
    }
}

#[test]
fn expected_case_counts_cover_boundaries_and_both_lookup_modes() {
    let trace = expected_trace(Target::X86_64);
    for (prefix, expected) in [
        ("invalid ", 12),
        ("failure ", 10),
        ("failure-null ", 2),
        ("copy ", 28),
        ("alias ", 8),
        ("registers ", 2),
        ("register-controls ", 2),
    ] {
        assert_eq!(
            trace
                .lines()
                .filter(|line| line.starts_with(prefix))
                .count(),
            expected
        );
    }
    for mode in ["name", "ordinal"] {
        for length in [0, 1, 2, 3, 7, 16, 257] {
            for ignored in [0, 1] {
                assert!(trace.contains(&format!(
                    "copy via={mode} size={length} ignored={ignored} result=0"
                )));
            }
        }
        assert!(trace.contains(&format!("failure via={mode} size=4294967295 result=1005")));
    }
}

#[test]
fn caller_seh_requires_real_catch_finally_continuation_and_retry() {
    let trace = expected_unwind_trace(false);
    assert_eq!(trace.lines().count(), BUILTIN_UNWIND_OBSERVATIONS);
    verify_unwind_trace(&trace, false).unwrap();
    for (index, _) in trace.lines().enumerate() {
        let mut lines: Vec<_> = trace.lines().collect();
        lines.remove(index);
        assert!(verify_unwind_trace(&(lines.join("\n") + "\n"), false).is_err());
        let mut lines: Vec<_> = trace.lines().collect();
        lines.insert(index, "unexpected extra row");
        assert!(verify_unwind_trace(&(lines.join("\n") + "\n"), false).is_err());
        if index + 1 < trace.lines().count() {
            let mut lines: Vec<_> = trace.lines().collect();
            lines.swap(index, index + 1);
            assert!(verify_unwind_trace(&(lines.join("\n") + "\n"), false).is_err());
        }
    }
    for token in [
        "caught=1",
        "finally=1",
        "abnormal=1",
        "continued=1",
        "stack=1",
        "persistent=1",
        "usable=1",
        "hook_calls=3",
        "code=80000100",
        "flags=00000001",
        "parameters=2",
        "module=fontsub.dll",
        "function=MergeFontPackage",
    ] {
        assert!(trace.contains(token));
        assert!(verify_unwind_trace(&trace.replacen(token, "WRONG", 1), false).is_err());
    }
    assert_eq!(
        trace
            .lines()
            .filter(|line| line.contains("retry=2 hook_calls=3"))
            .count(),
        2
    );
    assert!(UNWIND_SOURCE.contains("__try"));
    assert!(UNWIND_SOURCE.contains("__except(catch_filter(GetExceptionInformation()))"));
    assert!(UNWIND_SOURCE.contains("__finally"));
    assert!(UNWIND_SOURCE.contains("AbnormalTermination()"));
    assert!(UNWIND_SOURCE.contains("if (raise_calls <= 2) return;"));
    assert!(UNWIND_SOURCE.contains("real_raise(code, flags, count, information);"));
    assert!(UNWIND_SOURCE.contains("typedef void (__cdecl *stub_function)(void);"));
    for forbidden in [
        "AddVectoredExceptionHandler(",
        "longjmp(",
        "setjmp(",
        "EXCEPTION_CONTINUE_EXECUTION",
    ] {
        assert!(!UNWIND_SOURCE.contains(forbidden));
    }
}

#[test]
fn native_only_rows_are_exact_required_ordered_and_never_silently_dropped() {
    let builtin = expected_unwind_trace(false);
    let candidate = expected_unwind_trace(true);
    assert_eq!(builtin.lines().count(), BUILTIN_UNWIND_OBSERVATIONS);
    assert_eq!(candidate.lines().count(), CANDIDATE_UNWIND_OBSERVATIONS);
    verify_unwind_trace(&builtin, false).unwrap();
    verify_unwind_trace(&candidate, true).unwrap();
    assert!(verify_unwind_trace(&candidate, false).is_err());
    assert!(verify_unwind_trace(&builtin, true).is_err());
    assert_eq!(common_candidate_unwind(&candidate).unwrap(), builtin);
    for target in [Target::X86_64, Target::I686] {
        let main = expected_trace(target);
        verify_traces(
            &ProbeTraces {
                main: main.clone(),
                unwind: builtin.clone(),
            },
            target,
            false,
        )
        .unwrap();
        verify_traces(
            &ProbeTraces {
                main,
                unwind: candidate.clone(),
            },
            target,
            true,
        )
        .unwrap();
    }
    let lines: Vec<_> = candidate.lines().collect();
    for index in 0..lines.len() {
        let mut missing = lines.clone();
        missing.remove(index);
        let missing = missing.join("\n") + "\n";
        assert!(
            verify_unwind_trace(&missing, true).is_err(),
            "missing row {index}"
        );
        assert!(common_candidate_unwind(&missing).is_err());
        let mut duplicate = lines.clone();
        duplicate.insert(index, lines[index]);
        let duplicate = duplicate.join("\n") + "\n";
        assert!(
            verify_unwind_trace(&duplicate, true).is_err(),
            "duplicate row {index}"
        );
        assert!(common_candidate_unwind(&duplicate).is_err());
        if index + 1 < lines.len() {
            let mut reordered = lines.clone();
            reordered.swap(index, index + 1);
            let reordered = reordered.join("\n") + "\n";
            assert!(
                verify_unwind_trace(&reordered, true).is_err(),
                "reordered row {index}"
            );
            assert!(common_candidate_unwind(&reordered).is_err());
        }
    }
    for mode in ["name", "ordinal"] {
        for native_row in native_only_unwind_rows(mode) {
            assert_eq!(
                candidate.lines().filter(|line| *line == native_row).count(),
                1
            );
            assert!(!builtin.contains(&native_row));
            let wrong =
                candidate.replacen(&native_row, &native_row.replace("caught=1", "caught=0"), 1);
            assert!(
                common_candidate_unwind(&wrong).is_err(),
                "mutated native row {native_row}"
            );
            let unexpected =
                candidate.replacen(&native_row, &(native_row.clone() + " unexpected=1"), 1);
            assert!(
                common_candidate_unwind(&unexpected).is_err(),
                "extended native row {native_row}"
            );
        }
        let alien = format!("create-unwind via={mode} stage=surprise-native caught=1\n");
        assert!(common_candidate_unwind(&(candidate.clone() + &alien)).is_err());
        assert!(verify_unwind_trace(&(builtin.clone() + &alien), false).is_err());
    }
}

fn definition(target: Target, wine: bool) -> String {
    format!("LIBRARY fontsub.dll\nEXPORTS\nCreateFontPackage=mpf_CreateFontPackage @1\nMergeFontPackage{}=mpf_MergeFontPackage @2 PRIVATE\n",
        if wine && target == Target::I686 { "@0" } else { "" })
}

#[test]
fn private_policy_is_audited_in_both_linker_inputs_not_invented_pe_bits() {
    for target in [Target::X86_64, Target::I686] {
        for wine in [false, true] {
            let text = definition(target, wine);
            verify_definition(&text, target, wine).unwrap();
            for wrong in [
                text.replace(" PRIVATE", ""),
                text.replace(" @1", " @1 PRIVATE"),
                text.replace(" @2", " @3"),
                text.replace("CreateFontPackage=", "CreateFontPackage@68="),
                text.replace("fontsub.dll", "wrong.dll"),
                text.replace(" @2", " @1"),
            ] {
                assert!(verify_definition(&wrong, target, wine).is_err(), "{wrong}");
            }
            assert!(verify_definition(&(text + "Extra @3\n"), target, wine).is_err());
        }
    }
    assert!(verify_definition(&definition(Target::I686, true), Target::I686, false).is_err());
}

#[test]
fn pe_checks_reject_wrong_lane_and_truncated_headers() {
    for target in [Target::X86_64, Target::I686] {
        let mut image = vec![0u8; 256];
        image[..2].copy_from_slice(b"MZ");
        image[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
        image[64..68].copy_from_slice(b"PE\0\0");
        image[68..70].copy_from_slice(&target.pe_headers().0.to_le_bytes());
        image[84..86].copy_from_slice(&64u16.to_le_bytes());
        image[88..90].copy_from_slice(&target.pe_headers().1.to_le_bytes());
        verify_pe(&image, target).unwrap();
        let other = if target == Target::I686 {
            Target::X86_64
        } else {
            Target::I686
        };
        assert!(verify_pe(&image, other).is_err());
        for length in [0, 1, 63, 64, 89, 151] {
            assert!(verify_pe(&image[..length], target).is_err());
        }
        image[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(verify_pe(&image, target).is_err());
    }
}

#[test]
fn loader_proof_rejects_fallback_duplicates_and_failure_markers() {
    let path = "Z:\\repo\\target\\fontsub.dll";
    let main = format!("loaded module: {path}\n");
    let unwind = format!("loaded unwind module: {path}\n");
    verify_loaded(main.as_bytes(), path).unwrap();
    verify_unwind_loaded(unwind.as_bytes(), path).unwrap();
    for wrong in [
        String::new(),
        main.repeat(2),
        main.replace("Z:\\repo\\target", "C:\\windows\\system32"),
        main.clone() + "setup/probe failure: bad\n",
        main + "unhandled page fault\n",
    ] {
        assert!(verify_loaded(wrong.as_bytes(), path).is_err());
    }
    for wrong in [
        String::new(),
        unwind.repeat(2),
        unwind.clone() + "unwind failure: bad\n",
        unwind.replace("fontsub.dll", "other.dll"),
    ] {
        assert!(verify_unwind_loaded(wrong.as_bytes(), path).is_err());
    }
}

#[test]
fn normalization_and_full_diffs_preserve_all_evidence() {
    assert_eq!(normalize(b"a\r\nb\r\n").unwrap(), "a\nb\n");
    assert!(normalize(&[255]).is_err());
    let diff = differences("a\nb\nc\n", "x\nb\ny\nz\n");
    for line in ["line 1", "line 3", "line 4", "<missing>"] {
        assert!(diff.contains(line));
    }
    assert!(!differences("a\n", "a").is_empty());
    assert!(differences("a\n", "a\n").is_empty());
    assert_eq!(
        windows_path(Path::new("/repo/target/fontsub.dll")).unwrap(),
        "Z:\\repo\\target\\fontsub.dll"
    );
    for bad in ["relative", "/bad\\path", "/bad\npath", "/bad\"path", "/é"] {
        assert!(windows_path(Path::new(bad)).is_err());
    }
    assert!(verify_no_static_import(" DLL Name: FONTSUB.DLL\n").is_err());
    verify_no_static_import(" DLL Name: KERNEL32.dll\n").unwrap();
}

#[test]
fn bounded_commands_pin_repo_local_state_and_native_only_loading() {
    let root = Path::new("/repo");
    let work = root.join("target/fontsub-live");
    let session = WineSession {
        root,
        work: work.clone(),
        server: OsStr::new("/tools/wineserver"),
        native: true,
        active: false,
    };
    let command = session.command(OsStr::new("/tools/wine"), "60s");
    assert_eq!(command.get_program(), OsStr::new("/usr/bin/timeout"));
    assert_eq!(
        args(&command),
        [
            "--kill-after=3s",
            "60s",
            "/usr/bin/bwrap",
            "--die-with-parent",
            "--unshare-user",
            "--disable-userns",
            "--unshare-net",
            "--cap-drop",
            "ALL",
            "--ro-bind",
            "/",
            "/",
            "--bind",
            "/repo",
            "/repo",
            "--bind",
            "/repo/target/fontsub-live/tmp",
            "/tmp",
            "--ro-bind",
            "/repo/target/fontsub-live/run",
            "/run",
            "--ro-bind",
            "/repo/target/fontsub-live/dev",
            "/dev",
            "--dev-bind",
            "/dev/null",
            "/dev/null",
            "--bind",
            "/repo/target/fontsub-live/dev/shm",
            "/dev/shm",
            "--chdir",
            "/repo",
            "--",
            "/tools/wine",
        ]
    );
    let shutdown = session.command(session.server, "60s");
    let wine_args = args(&command);
    let shutdown_args = args(&shutdown);
    assert_eq!(
        &wine_args[..wine_args.len() - 1],
        &shutdown_args[..shutdown_args.len() - 1]
    );
    assert_eq!(shutdown_args.last().unwrap(), "/tools/wineserver");
    assert_eq!(
        command.get_envs().collect::<Vec<_>>(),
        shutdown.get_envs().collect::<Vec<_>>()
    );
    assert_eq!(
        env_value(&command, "WINESERVER"),
        Some(OsStr::new("/tools/wineserver"))
    );
    assert_eq!(
        env_value(&command, "WINEDLLOVERRIDES"),
        Some(OsStr::new("fontsub=n"))
    );
    assert_eq!(
        env_value(&command, "WINEPREFIX"),
        Some(work.join("prefix").as_os_str())
    );
    assert_eq!(env_value(&command, "WINEARCH"), Some(OsStr::new("win64")));
    assert_eq!(
        env_value(&command, "CARGO_HOME"),
        Some(OsStr::new(
            "/repo/target/version-runtime-live-runner/cargo-home"
        ))
    );
    assert_eq!(
        env_value(&command, "TMPDIR"),
        Some(OsStr::new("/repo/target/fontsub-live/tmp"))
    );
    for key in ["TMP", "TEMP"] {
        assert_eq!(env_value(&command, key), Some(work.join("tmp").as_os_str()));
    }
    for key in [
        "HOME",
        "XDG_CACHE_HOME",
        "XDG_RUNTIME_DIR",
        "CARGO_TARGET_DIR",
    ] {
        assert!(Path::new(env_value(&command, key).unwrap()).starts_with("/repo/target"));
    }
    assert!(format!("{command:?}").contains("env -i "));
    assert!(command.get_envs().all(|(key, value)| value.is_some()
        && [
            "PATH",
            "HOME",
            "TMPDIR",
            "TMP",
            "TEMP",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_DIRS",
            "XDG_DATA_DIRS",
            "CARGO_HOME",
            "CARGO_TARGET_DIR",
            "RUSTUP_AUTO_INSTALL",
            "RUSTUP_NO_UPDATE_CHECK",
            "LC_ALL",
            "TZ",
            "WINESERVER",
            "WINEPREFIX",
            "WINEARCH",
            "WINEDEBUG",
            "WINEDLLOVERRIDES",
        ]
        .iter()
        .any(|allowed| key == OsStr::new(allowed))));
    for key in [
        "LD_PRELOAD",
        "LD_AUDIT",
        "LD_LIBRARY_PATH",
        "LIBRARY_PATH",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "RUSTC_WRAPPER",
    ] {
        assert!(!command.get_envs().any(|(name, _)| name == OsStr::new(key)));
    }
    assert_eq!(
        env_value(&command, "PATH"),
        Some(OsStr::new("/usr/bin:/bin"))
    );
    let compile = compile_probe(root, &work, OsStr::new(Target::X86_64.gcc()));
    assert_eq!(
        &args(&compile)[2..wine_args.len() - 1],
        &wine_args[2..wine_args.len() - 1]
    );
    let text = include_str!("../live_runtime_oracle.rs");
    assert!(text.contains("[(\"-k\", \"shutdown-kill\"), (\"-w\", \"shutdown-wait\")]"));
}

#[test]
fn bubblewrap_enforces_repo_backed_tmp_shm_and_private_network() {
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixListener;

    if let Some(work) = env::var_os("MPF_ORACLE_CONFINEMENT_CHILD") {
        let work = PathBuf::from(work);
        let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap();
        // Check the effective mounts, without attempting any out-of-repo write.
        for path in ["/", "/run", "/run/user", "/dev"] {
            let mount = mounts
                .lines()
                .map(|line| line.split_whitespace().collect::<Vec<_>>())
                .filter(|fields| Path::new(path).starts_with(fields[4]))
                .max_by_key(|fields| fields[4].len())
                .unwrap();
            assert!(
                mount[5].split(',').any(|flag| flag == "ro"),
                "{path}: {mount:?}"
            );
        }
        let run = fs::metadata("/run").unwrap();
        let backing = fs::metadata(work.join("run")).unwrap();
        assert_eq!((run.dev(), run.ino()), (backing.dev(), backing.ino()));
        assert!(fs::read_dir("/run").unwrap().next().is_none());
        assert!(new_file(Path::new("/run/must-not-write")).is_err());
        for key in [
            "LD_PRELOAD",
            "LD_AUDIT",
            "LD_LIBRARY_PATH",
            "LIBRARY_PATH",
            "DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
            "RUSTC_WRAPPER",
        ] {
            assert!(env::var_os(key).is_none(), "inherited {key}");
        }
        assert_eq!(env::var_os("PATH"), Some(OsString::from("/usr/bin:/bin")));
        assert_ne!(
            fs::read_link("/proc/self/ns/net").unwrap(),
            PathBuf::from(env::var_os("MPF_ORACLE_HOST_NETNS").unwrap())
        );
        for (visible, backing) in [
            ("/tmp/confinement-file", work.join("tmp/confinement-file")),
            (
                "/dev/shm/confinement-file",
                work.join("dev/shm/confinement-file"),
            ),
        ] {
            write_new(visible, b"repo-only\n").unwrap();
            assert_eq!(fs::read(&backing).unwrap(), b"repo-only\n");
            let a = fs::metadata(visible).unwrap();
            let b = fs::metadata(backing).unwrap();
            assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        }
        let _socket = UnixListener::bind("/tmp/confinement.sock").unwrap();
        let a = fs::metadata("/tmp/confinement.sock").unwrap();
        let b = fs::metadata(work.join("tmp/confinement.sock")).unwrap();
        assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        let mut devices = fs::read_dir("/dev")
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        devices.sort();
        assert_eq!(devices, [OsStr::new("null"), OsStr::new("shm")]);
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let parent = artifact_parent(&root, "fontsub-runtime-live-oracle").unwrap();
    let work = parent.join(format!("host-confinement-{}", std::process::id()));
    fs::create_dir(&work).unwrap();
    prepare(&work).unwrap();
    let synthetic = work.join("synthetic");
    fs::create_dir(&synthetic).unwrap();
    std::os::unix::fs::symlink(root.join("target"), synthetic.join("target")).unwrap();
    assert!(artifact_parent(&synthetic, "escape").is_err());
    let synthetic = work.join("synthetic-parent");
    fs::create_dir(&synthetic).unwrap();
    fs::create_dir(synthetic.join("target")).unwrap();
    std::os::unix::fs::symlink(root.join("target"), synthetic.join("target/escape")).unwrap();
    assert!(artifact_parent(&synthetic, "escape").is_err());
    let target_file = work.join("sentinel");
    write_new(&target_file, b"unchanged").unwrap();
    let link = work.join("file-link");
    std::os::unix::fs::symlink(&target_file, &link).unwrap();
    assert!(write_new(&link, b"overwrite").is_err());
    assert!(copy_new(&target_file, &link).is_err());
    let dangling = work.join("dangling-link");
    std::os::unix::fs::symlink(work.join("absent"), &dangling).unwrap();
    assert!(write_new(&dangling, b"overwrite").is_err());
    let log_link = work.join("symlink-test.invocation.txt");
    std::os::unix::fs::symlink(&target_file, &log_link).unwrap();
    assert!(logged(
        &mut bounded(&root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "symlink-test"
    )
    .is_err());
    assert_eq!(fs::read(&target_file).unwrap(), b"unchanged");
    for name in ["home", "tmp", "xdg", "cargo-home", "run", "dev"] {
        let existing = work.join(format!("existing-{name}"));
        fs::create_dir(&existing).unwrap();
        std::os::unix::fs::symlink(&work, existing.join(name)).unwrap();
        assert!(prepare(&existing).is_err(), "accepted symlink {name}");
    }
    checked(
        bounded(&root, &work, env::current_exe().unwrap().as_os_str(), "10s")
            .args([
                "--exact",
                "contract::bubblewrap_enforces_repo_backed_tmp_shm_and_private_network",
                "--nocapture",
            ])
            .env("MPF_ORACLE_CONFINEMENT_CHILD", &work)
            .env(
                "MPF_ORACLE_HOST_NETNS",
                fs::read_link("/proc/self/ns/net").unwrap(),
            ),
        &work,
        "confinement-host",
    )
    .unwrap();
    for relative in [
        "tmp/confinement-file",
        "dev/shm/confinement-file",
        "tmp/confinement.sock",
    ] {
        assert!(work.join(relative).exists());
    }
}

#[test]
fn both_build_lanes_are_offline_and_architecture_specific() {
    let root = Path::new("/repo");
    let work = root.join("target/fontsub-live");
    for target in [Target::X86_64, Target::I686] {
        let command = build_candidate(
            root,
            &work,
            Path::new("/installed/bin/cargo"),
            LiveOptions {
                target,
                build_std: target == Target::I686,
            },
        )
        .unwrap();
        assert!(format!("{command:?}").contains("env -i "));
        assert_eq!(
            env_value(&command, "PATH"),
            Some(OsStr::new("/installed/bin:/usr/bin:/bin"))
        );
        let args = args(&command);
        assert!(args
            .windows(3)
            .any(|args| args == ["run", "--locked", "--offline"]));
        assert!(args.iter().any(|arg| arg == "fontsub-dll"));
        assert_eq!(
            args.iter().any(|arg| arg == "--build-std"),
            target == Target::I686
        );
        assert_eq!(
            args.iter().any(|arg| arg == "--target"),
            target == Target::I686
        );
        assert!(target.candidate().contains(if target == Target::I686 {
            "/i686/"
        } else {
            "runtime/fontsub.dll"
        }));
        let compile = compile_probe(root, &work, OsStr::new(target.gcc()));
        assert!(args_for_source(&compile, "fontsub-runtime-oracle.c"));
        assert!(!format!("{compile:?}").contains("-lfontsub"));
    }
}

fn args_for_source(command: &Command, suffix: &str) -> bool {
    command
        .get_args()
        .any(|arg| arg.to_string_lossy().ends_with(suffix))
}

#[test]
fn i686_seh_workaround_is_explicit_and_does_not_patch_the_dll() {
    let tools = UnwindTools {
        clang: "/tools/clang".into(),
        objcopy: "/tools/objcopy".into(),
        dlltool: "/tools/dlltool".into(),
    };
    let root = Path::new("/repo");
    let work = root.join("target/fontsub-live");
    let steps = unwind_build_steps(root, &work, &tools, OsStr::new("/tools/gcc"), Target::I686);
    assert_eq!(
        steps.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        [
            "unwind-preprocess",
            "unwind-compile",
            "unwind-objcopy",
            "unwind-dlltool",
            "unwind-link"
        ]
    );
    for (_, command) in &steps {
        let args = args(command);
        assert_eq!(args[0], "--kill-after=3s");
        assert!(args.iter().all(|arg| !arg.ends_with("fontsub.dll")));
    }
    assert!(args(&steps[0].1).contains(&"--target=i686-w64-windows-gnu".into()));
    assert!(args(&steps[0].1).contains(&"-E".into()));
    assert!(args(&steps[1].1).contains(&"--target=i686-pc-windows-msvc".into()));
    assert!(args(&steps[2].1).contains(&"--remove-section=.sxdata".into()));
    assert!(SEH_HANDLER_DEF.contains("_except_handler3"));
    assert!(args_for_source(&steps[4].1, "libunwind-handler.a"));
    assert!(args(&steps[4].1).contains(&"-Wl,--fatal-warnings".into()));
    let x64 = unwind_build_steps(
        root,
        &work,
        &tools,
        OsStr::new("/tools/gcc"),
        Target::X86_64,
    );
    assert_eq!(x64.len(), 2);
    assert!(args(&x64[0].1).contains(&"--target=x86_64-w64-windows-gnu".into()));
}

#[test]
fn exact_pin_and_source_contract_have_no_signature_invention() {
    assert_eq!(WINE_PIN, "9f8c4ae4d35c7ff4153267aba9618c026f5f5583");
    assert_eq!(PINNED_SOURCES.len(), 4);
    for (path, digest) in PINNED_SOURCES {
        assert!(path.starts_with("dlls/fontsub/") || path == "include/fontsub.h");
        assert_eq!(digest.len(), 64);
    }
    assert!(WINE_SPEC.contains("@ cdecl CreateFontPackage("));
    assert!(WINE_SPEC.ends_with("@ stub MergeFontPackage\n"));
    assert!(PROBE_SOURCE.contains("source[0] = 0;"));
    assert!(PROBE_SOURCE.contains("source[1] = 0xff;"));
    assert!(PROBE_SOURCE.contains("typedef ULONG (__cdecl *create_function)"));
    for callback in [
        "*(__cdecl *alloc_function)",
        "*(__cdecl *realloc_function)",
        "(__cdecl *free_function)",
    ] {
        assert!(PROBE_SOURCE.contains(callback));
    }
    assert!(!PROBE_SOURCE.contains("WINAPI *create_function"));
}
