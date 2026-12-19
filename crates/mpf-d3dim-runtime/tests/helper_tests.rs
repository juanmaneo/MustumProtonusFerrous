use super::*;

const PATH: &str = r"Z:\fixture\d3dim.dll";

fn diagnostics() -> String {
    let mut s = format!("{PATH}\n");
    for name in diagnostic_names(Target::X86) {
        for width in [16, 8] {
            s.push_str(&format!(
                "wine: Call from {:0width$x} (kernelbase.dll+00018a2b) to unimplemented function d3dim.dll.{name}, aborting\n",
                0x7b001234u64
            ));
        }
    }
    s
}

#[test]
fn free_space_guard_accepts_threshold_and_fails_closed() {
    for available in [MIN_FREE_BYTES, MIN_FREE_BYTES + 1, u64::MAX] {
        assert!(check_available_space(&format!("  Avail\n  {available}\n")).is_ok());
    }
    for available in [0, 1, MIN_FREE_BYTES - 1] {
        let error = check_available_space(&format!("Avail\n{available}\n")).unwrap_err();
        assert!(error.contains("stop before large write"));
    }
    for report in [
        "",
        "Avail\n",
        "Avail\n\n",
        "Available\n9999999999\n",
        "Avail\n+9999999999\n",
        "Avail\n-1\n",
        "Avail\n18446744073709551616\n",
        "Avail\n9999999999\nextra\n",
    ] {
        assert!(check_available_space(report).is_err(), "{report:?}");
    }
}

#[test]
fn trace_totals_are_derived_from_inventory_and_matrix_dimensions() {
    let target = Target::X86;
    let trace = expected_trace(target);
    let n = EXPORTS.len();
    let calls = [4 * n, n, n];
    let stub_calls: usize = calls.iter().sum();
    let catches = stub_calls + 1;
    let retries = 2 * n;
    let header_lines = n + 4;
    let fixed_lines_per_phase = ENTRY_CASES_PER_PHASE + 7;
    let formula = header_lines
        + 3 * fixed_lines_per_phase
        + stub_calls
        + 1 // local control
        + 1; // final completion
    assert_eq!(formula, 7 * n + 3 * ENTRY_CASES_PER_PHASE + 27);
    assert_eq!(trace.lines().count(), formula);
    assert_eq!(formula, 2998);
    assert_eq!(stub_calls, 78);
    assert_eq!(catches, 79);
    assert_eq!(retries, 26);
    assert_eq!(ENTRY_CASES_PER_PHASE, 960);
    assert_eq!(
        trace
            .lines()
            .filter(|s| s.starts_with("entry phase="))
            .count(),
        3 * ENTRY_CASES_PER_PHASE
    );
    assert_eq!(
        trace
            .lines()
            .filter(|s| s.starts_with("entry phase=") && s.contains("calls=1 "))
            .count(),
        3 * 6 * 5 * 4
    );
    assert_eq!(
        trace
            .lines()
            .filter(|s| s.starts_with("entry phase=") && s.contains("calls=0 "))
            .count(),
        3 * ENTRY_CASES_PER_PHASE - 3 * 6 * 5 * 4
    );
    assert_eq!(
        trace
            .lines()
            .filter(|s| s.starts_with("unwind phase="))
            .count(),
        stub_calls
    );
    assert_eq!(
        trace.lines().filter(|s| s.contains("hook_calls=3")).count(),
        retries
    );
    let names = diagnostic_names(target);
    assert_eq!(names.len(), catches);
    for export in EXPORTS {
        assert_eq!(
            names.iter().filter(|name| name.as_str() == export).count(),
            6
        );
    }
    let normalized = normalize_stderr(target, PATH, &diagnostics()).unwrap();
    assert_eq!(normalized.lines().count(), 1 + 2 * catches);
    assert_eq!(normalized.lines().count(), 159);
    assert!(trace.ends_with(&format!(
        "complete loads=6 unloads=6 reloads=2 entry_cases={} catches={catches} stubs={stub_calls} retry={retries} controls=1\n",
        3 * ENTRY_CASES_PER_PHASE
    )));
}

#[test]
fn pinned_sources_target_and_mutation_guards_are_independent() {
    assert_eq!(PIN, "9f8c4ae4d35c7ff4153267aba9618c026f5f5583");
    assert_eq!(SOURCES.len(), 16);
    assert_eq!(SOURCES[0].0, "dlls/d3dim/Makefile.in");
    assert_eq!(
        SOURCES[0].1,
        "83fac224dae2609c5dedd7c237b50b3be769ce4ca43767accabfc8bd64d28cdb"
    );
    assert_eq!(SOURCES[1].0, "dlls/d3dim/d3dim.spec");
    assert_eq!(
        SOURCES[1].1,
        "9a1c4796499f7adb8bc7c1ad8831ef33f6f0c55b2e75d8c1e81d156858545eff"
    );
    assert_eq!(SOURCES[3].0, "libs/winecrt0/crt_dllmain.c");
    assert_eq!(
        SOURCES[3].1,
        "3de7afca3674f57ccbc0f9307c0ea4df9ce9084bb5fbbcf41d3a5b1c6bf9c406"
    );
    for (_, hash) in SOURCES {
        assert_eq!(hash.len(), 64);
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    let target = Target::X86;
    assert_eq!(Target::parse(None), Ok(target));
    assert_eq!(
        Target::parse(Some(std::ffi::OsStr::new("i686-pc-windows-gnu"))),
        Ok(target)
    );
    assert!(Target::parse(Some(std::ffi::OsStr::new("aarch64-pc-windows-gnu"))).is_err());
    assert_eq!(target.triple(), "i686-pc-windows-gnu");
    assert_eq!(target.installed(), "/usr/lib/wine/i386-windows/d3dim.dll");
    assert_eq!(target.candidate(), "target/d3dim-runtime/i686/d3dim.dll");
    assert_eq!(target.characteristics(), 0x0140);
    assert!(windows_path(Path::new("/a b")).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
    for f in [
        altered_entry,
        altered_export,
        altered_payload,
        altered_prefer,
        unmark,
    ] {
        assert!(f(b"short").is_err());
    }
    assert!(require_characteristics(b"short", target).is_err());
}

#[test]
fn export_mutation_uses_ordinal_one_and_preserves_spec_order() {
    assert_eq!(EXPORTS.len(), 13);
    assert_eq!(EXPORTS[8], "FlushD3DDevices2");
    assert_eq!(EXPORTS[9], "FlushD3DDevices");
    let mut sorted = EXPORTS.iter().copied().enumerate().collect::<Vec<_>>();
    sorted.sort_by_key(|(_, name)| *name);
    assert_eq!(sorted[8], (9, "FlushD3DDevices"));
    assert_eq!(sorted[9], (8, "FlushD3DDevices2"));
    // Move ordinal one away from the first name slot to prove the full scan.
    sorted.swap(0, 1);
    let first_index = sorted
        .iter()
        .position(|(ordinal, _)| *ordinal == 0)
        .unwrap();
    assert_eq!(first_index, 1);

    let names_at = 576usize;
    let ordinals_at = names_at + EXPORTS.len() * 4;
    let strings_at = ordinals_at + EXPORTS.len() * 2;
    let strings_size = sorted.iter().map(|(_, name)| name.len() + 1).sum::<usize>();
    let image_size = (strings_at + strings_size).next_multiple_of(512);
    let mut image = vec![0u8; image_size];
    image[..2].copy_from_slice(b"MZ");
    image[60..64].copy_from_slice(&128u32.to_le_bytes());
    image[128..132].copy_from_slice(b"PE\0\0");
    image[132..134].copy_from_slice(&0x014cu16.to_le_bytes());
    image[134..136].copy_from_slice(&1u16.to_le_bytes());
    image[148..150].copy_from_slice(&224u16.to_le_bytes());
    image[152..154].copy_from_slice(&0x010bu16.to_le_bytes());
    let dirs = 152 + 96;
    image[dirs..dirs + 4].copy_from_slice(&0x1000u32.to_le_bytes());
    let section = 152 + 224;
    assert!(section + 40 <= 512);
    image[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    image[section + 16..section + 20].copy_from_slice(&((image_size - 512) as u32).to_le_bytes());
    image[section + 20..section + 24].copy_from_slice(&512u32.to_le_bytes());
    image[528..532].copy_from_slice(&1u32.to_le_bytes());
    image[532..536].copy_from_slice(&(EXPORTS.len() as u32).to_le_bytes());
    image[536..540].copy_from_slice(&(EXPORTS.len() as u32).to_le_bytes());
    image[544..548].copy_from_slice(&(0x1000 + names_at as u32 - 512).to_le_bytes());
    image[548..552].copy_from_slice(&(0x1000 + ordinals_at as u32 - 512).to_le_bytes());
    let mut next = strings_at;
    let mut first = 0;
    for (i, &(ordinal_index, name)) in sorted.iter().enumerate() {
        let rva = 0x1000 + next as u32 - 512;
        image[names_at + i * 4..names_at + (i + 1) * 4].copy_from_slice(&rva.to_le_bytes());
        image[ordinals_at + i * 2..ordinals_at + (i + 1) * 2]
            .copy_from_slice(&(ordinal_index as u16).to_le_bytes());
        image[next..next + name.len()].copy_from_slice(name.as_bytes());
        if ordinal_index == 0 {
            first = next;
        }
        next += name.len() + 1;
    }
    assert_eq!(next, strings_at + strings_size);
    let altered = altered_export(&image).unwrap();
    let changes = image
        .iter()
        .zip(&altered)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(at, (a, b))| (at, *a, *b))
        .collect::<Vec<_>>();
    assert_eq!(changes, [(first, b'D', b'X')]);
    assert!(altered_export(&altered).is_err());
    for ordinal_index in [1usize, 8, 9, 12] {
        let slot = sorted
            .iter()
            .position(|(index, _)| *index == ordinal_index)
            .unwrap();
        let word_at = ordinals_at + slot * 2;
        assert_eq!(word(&image, word_at).unwrap(), ordinal_index as u16);
        let rva = dword(&image, names_at + slot * 4).unwrap();
        let at = raw_offset(&image, rva).unwrap();
        let expected = format!("{}\0", EXPORTS[ordinal_index]);
        assert_eq!(&image[at..at + expected.len()], expected.as_bytes());
        let mut duplicate = image.clone();
        duplicate[word_at..word_at + 2].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            altered_export(&duplicate).unwrap_err(),
            "duplicate ordinal-one export"
        );
    }
    let ordinal_slot = ordinals_at + first_index * 2;
    image[ordinal_slot..ordinal_slot + 2].copy_from_slice(&1u16.to_le_bytes());
    assert!(altered_export(&image).is_err());
}

#[test]
fn characteristics_are_exact_and_negative_mutation_sets_only_prefer() {
    let target = Target::X86;
    let first = format!(
        "pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=0 characteristics={:04x}",
        target.characteristics()
    );
    assert_eq!(expected_trace(target).lines().next(), Some(first.as_str()));
    let mut image = vec![0u8; 512];
    image[..2].copy_from_slice(b"MZ");
    image[60..64].copy_from_slice(&128u32.to_le_bytes());
    image[128..132].copy_from_slice(b"PE\0\0");
    image[132..134].copy_from_slice(&0x014cu16.to_le_bytes());
    image[152..154].copy_from_slice(&0x010bu16.to_le_bytes());
    image[128 + 0x5e..128 + 0x60].copy_from_slice(&0x0140u16.to_le_bytes());
    require_characteristics(&image, target).unwrap();
    let altered = altered_prefer(&image).unwrap();
    policy::require_prefer(&altered, true).unwrap();
    assert!(require_characteristics(&altered, target).is_err());
    assert!(policy::require_prefer(&altered, false).is_err());
    assert!(altered_prefer(&altered).is_err());
    let changes = image
        .iter()
        .zip(&altered)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(at, (a, b))| (at, *a ^ *b))
        .collect::<Vec<_>>();
    assert_eq!(changes, [(128 + 0x5e, 0x10)]);
    let mut wrong = image;
    wrong[128 + 0x5e..128 + 0x60].copy_from_slice(&0x0100u16.to_le_bytes());
    policy::require_prefer(&wrong, false).unwrap();
    assert!(require_characteristics(&wrong, target).is_err());
}

#[test]
fn all_thirteen_exports_are_sorted_named_unknown_signature_stubs() {
    assert_eq!(expected_spec(), include_str!("data/d3dim.spec"));
    assert_eq!(
        include_str!("data/Makefile.in"),
        "MODULE    = d3dim.dll\nENABLE_ARCHS = i386\n\nVER_FILEDESCRIPTION_STR = \"Wine Direct3D Immediate Mode Utility Functions\"\nVER_PRODUCTVERSION      = 5,3,2180,14\n"
    );
    let source = include_str!("data/d3dim-runtime-oracle.c");
    let inventory = source
        .split_once("static const struct stub_row stubs[] = {\n")
        .unwrap()
        .1
        .split_once("};\n_Static_assert(ARRAY_COUNT(stubs) == 13")
        .unwrap()
        .0;
    let rows = inventory.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), EXPORTS.len());
    for (index, (row, name)) in rows.iter().zip(EXPORTS.iter()).enumerate() {
        let comma = if index + 1 == EXPORTS.len() { "" } else { "," };
        assert_eq!(*row, format!("    {{{}, \"{name}\"}}{comma}", index + 1));
    }
    assert!(source.contains("unsigned char seen[ARRAY_COUNT(stubs)]"));
    assert!(source.contains(
        "static int mark_export_seen(unsigned char seen[ARRAY_COUNT(stubs)], SIZE_T index)"
    ));
    assert!(source.contains(
        "static const SIZE_T boundaries[] = {0, 1, ARRAY_COUNT(stubs) - 2, ARRAY_COUNT(stubs) - 1};"
    ));
    assert!(source.contains(
        "static const SIZE_T invalid[] = {ARRAY_COUNT(stubs), ARRAY_COUNT(stubs) + 1, 65535};"
    ));
    assert!(source.contains("if (i && strcmp(previous, text) >= 0)"));
    assert!(source.contains("{9, \"FlushD3DDevices2\"}"));
    assert!(source.contains("{10, \"FlushD3DDevices\"}"));
    assert!(source.contains("resource_bytes(module, \"policy\", \"loaded\", 0);"));
    let trace = expected_trace(Target::X86);
    assert!(trace
        .contains("exports base=1 functions=13 names=13 code=13 forwarders=0 entry_exported=0\n"));
    for (index, name) in EXPORTS.iter().enumerate() {
        assert!(trace.contains(&format!(
            "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
            index + 1
        )));
        let calls = trace
            .lines()
            .filter(|line| {
                line.starts_with("unwind phase=") && line.contains(&format!("function={name} "))
            })
            .collect::<Vec<_>>();
        assert_eq!(calls.len(), 6);
        for mode in ["name", "ordinal"] {
            for retry in [0, 2] {
                assert!(calls.iter().any(|line| line.starts_with(&format!(
                    "unwind phase=initial ordinal={} via={mode} retry={retry} ",
                    index + 1
                ))));
            }
        }
        for call in calls {
            assert!(call.contains("code=80000100 flags=00000001 parameters=2 module=d3dim.dll "));
            assert!(call.contains(
                "caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1"
            ));
        }
    }
    for phase in ["initial", "reload1", "reload2"] {
        assert!(trace.contains(&resources::row("normal", phase, false)));
    }
    assert_eq!(resources::trace(false).lines().count(), 31);
}

#[test]
fn probe_import_audit_rejects_module_and_backend_dependencies() {
    let valid = "  DLL Name: KERNEL32.dll\n  DLL Name: msvcrt.dll\n";
    assert!(audit_probe_imports(valid).is_ok());
    assert!(audit_probe_imports(
        "DLL Name: kernel32.dll\nDLL Name: api-ms-win-crt-runtime-l1-1-0.dll\n"
    )
    .is_ok());
    for forbidden in [
        "d3dim.dll",
        "D3DIM.DLL",
        "d3d8.dll",
        "DDRAW.DLL",
        "wined3d.dll",
        "d3d9.dll",
        "advapi32.dll",
        "unexpected.dll",
        "kernel32.dll",
    ] {
        assert!(
            audit_probe_imports(&format!("{valid}DLL Name: {forbidden}\n")).is_err(),
            "{forbidden}"
        );
    }
    assert!(audit_probe_imports("").is_err());
    assert!(audit_probe_imports("DLL Name: kernel32.dll\n").is_err());
    assert!(audit_probe_imports("DLL Name: msvcrt.dll\n").is_err());
}

#[test]
fn rejection_controls_validate_entire_stdout_and_stderr() {
    let target = Target::X86;
    let trace = expected_trace(target);
    for (control, reason, end) in [
        (
            "altered-prefer",
            "unexpected prefer-native DllCharacteristics bit",
            "pe subsystem=",
        ),
        (
            "altered-export",
            "wrong export name or ordinal",
            "exports base=",
        ),
        (
            "altered-entry",
            "module not registered as attached DLL with thread calls disabled",
            "loader phase=initial ",
        ),
        (
            "altered-payload",
            "incorrect exception code/flags/parameters/string pointers",
            "unwind phase=initial ",
        ),
    ] {
        let stdout = trace.split_once(end).unwrap().0;
        let mut stderr = format!("{PATH}\n");
        if control == "altered-payload" {
            for (module, name) in [("d3dim.dll", "positive-control"), ("X3dim.dll", EXPORTS[0])] {
                for width in [16, 8] {
                    stderr.push_str(&format!(
                        "wine: Call from {:0width$x} (kernelbase.dll+00018a2b) to unimplemented function {module}.{name}, aborting\n",
                        0x7b001234u64
                    ));
                }
            }
            stderr.push_str(&format!(
                "unwind payload: phase=filter expected={} code=80000100 flags=00000001 parameters=2 module=0 function=1\n",
                EXPORTS[0]
            ));
        }
        stderr.push_str(&format!("d3dim failure: {reason} (last-error=127)\n"));
        validate_rejection(target, PATH, control, reason, stdout, &stderr).unwrap();
        for bad in [
            format!("{stderr}Assertion: safe_close(). Aborting.\n"),
            format!("unrelated\n{stderr}"),
            stderr.replacen("d3dim failure:", "unexpected\nd3dim failure:", 1),
            stderr.replace("last-error=127", "last-error=0127"),
            stderr.replace("last-error=127", "last-error=-1"),
            stderr.replace("last-error=127", "last-error=4294967296"),
            stderr.replace("last-error=127", "last-error=unknown"),
            stderr.replace(reason, "wrong failure"),
            stderr.replace(PATH, r"Z:\wrong.dll"),
            stderr.trim_end().to_owned(),
        ] {
            assert!(
                validate_rejection(target, PATH, control, reason, stdout, &bad).is_err(),
                "{control}: {bad:?}"
            );
        }
        assert!(validate_rejection(
            target,
            PATH,
            control,
            reason,
            &format!("{stdout}extra\n"),
            &stderr
        )
        .is_err());
        assert!(validate_rejection(target, PATH, "unknown", reason, stdout, &stderr).is_err());
    }
}

#[test]
fn resource_rejections_require_exact_output_and_canonical_error() {
    let stdout = "resource-load mode=normal stage=first tag=0 registered=1\n";
    for (control, reason) in [
        (
            "wrong-resource-handle",
            "resource inventory must contain exactly RT_VERSION/1/0",
        ),
        ("altered-version-positive", "version string query"),
    ] {
        let stderr = format!("{PATH}\nd3dim failure: {reason} (last-error=1813)\n");
        validate_rejection(Target::X86, PATH, control, reason, stdout, &stderr).unwrap();
        for bad in [
            format!("{stderr}Assertion: safe_close(). Aborting.\n"),
            format!("unexpected\n{stderr}"),
            stderr.replace(PATH, r"Z:\wrong.dll"),
            stderr.replace(reason, "wrong failure"),
            stderr.replace("1813", "01813"),
            stderr.replace("1813", "-1"),
            stderr.replace("1813", "4294967296"),
            stderr.replace("1813", "unknown"),
            stderr.trim_end().to_owned(),
        ] {
            assert!(validate_rejection(Target::X86, PATH, control, reason, stdout, &bad).is_err());
        }
        for bad in [
            "".to_owned(),
            format!("{stdout}extra\n"),
            resources::trace(false),
        ] {
            assert!(validate_rejection(Target::X86, PATH, control, reason, &bad, &stderr).is_err());
        }
    }
}

#[test]
fn missing_native_requires_exact_error_126_and_no_fallback() {
    let expected = "d3dim failure: ordinary LoadLibraryA (last-error=126)\n";
    validate_missing_native(91, "", expected).unwrap();
    for code in [0, 1, 90, 92, 126, -1] {
        assert!(validate_missing_native(code, "", expected).is_err());
    }
    for stdout in ["\n", "extra\n", "policy loaded=1\n"] {
        assert!(validate_missing_native(91, stdout, expected).is_err());
    }
    for stderr in [
        String::new(),
        expected.trim_end().to_owned(),
        format!("unrelated\n{expected}"),
        format!("{expected}Assertion: safe_close(). Aborting.\n"),
        format!("{expected}\n"),
        expected.replace("ordinary LoadLibraryA", "different failure"),
        expected.replace("126", "127"),
        expected.replace("126", "0126"),
        expected.replace("126", "-126"),
        expected.replace("126", "4294967296"),
        expected.replace("126", "unknown"),
    ] {
        assert!(
            validate_missing_native(91, "", &stderr).is_err(),
            "{stderr:?}"
        );
    }
}

#[test]
fn dispatcher_normalization_retains_every_line_and_only_masks_path_and_pc() {
    let s = diagnostics();
    let actual = normalize_stderr(Target::X86, PATH, &s).unwrap();
    assert_eq!(actual.lines().count(), 159);
    assert!(actual.starts_with("loaded module: <MODULE>\n"));
    assert!(actual.contains("(kernelbase.dll+00018a2b)"));
    assert_eq!(
        actual,
        normalize_stderr(Target::X86, PATH, &s.replace("7b001234", "7c001234")).unwrap()
    );
    for bad in [
        s.replace(PATH, r"Z:\other.dll"),
        s.replace("d3dim.dll.", "wrong.dll."),
        s.replace("00018a2b", "00018a2g"),
        s.replace("kernelbase.dll", "other.dll"),
        format!("{s}extra\n"),
        s.trim_end().to_owned(),
        s.replacen("7b001234", "00000000", 1),
        s.replacen("D3DFree", "WrongExport", 1),
        format!("{s}\n"),
        s.replacen("aborting", "continuing", 1),
        s.replacen("00018a2b", "0x018a2b", 1),
    ] {
        assert!(normalize_stderr(Target::X86, PATH, &bad).is_err());
    }
    let first = s.lines().nth(1).unwrap();
    let bad = s.replacen(&format!("{first}\n"), "", 1);
    assert!(normalize_stderr(Target::X86, PATH, &bad).is_err());
    let bad = s.replacen("00018a2b", "00018a2c", 1);
    assert!(normalize_stderr(Target::X86, PATH, &bad).is_err());
}
