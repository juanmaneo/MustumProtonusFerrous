use super::*;

fn w16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}
fn w32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
fn strz(b: &mut [u8], o: usize, s: &str) {
    b[o..o + s.len()].copy_from_slice(s.as_bytes());
}

fn version_block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    w16(
        &mut b,
        2,
        if kind == 1 {
            (value.len() / 2) as u16
        } else {
            value.len() as u16
        },
    );
    w16(&mut b, 4, kind);
    for c in key.encode_utf16().chain(std::iter::once(0)) {
        b.extend_from_slice(&c.to_le_bytes());
    }
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    b.extend_from_slice(value);
    for child in children {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        b.extend_from_slice(child);
    }
    let len = b.len() as u16;
    w16(&mut b, 0, len);
    b
}
fn version_string(key: &str, value: &str) -> Vec<u8> {
    let value: Vec<u8> = value
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    version_block(key, 1, &value, &[])
}
// Minimal synthetic PE32/PE32+ with a structured VS_VERSION_INFO hierarchy.
fn fixture(arch: pe::Arch) -> Vec<u8> {
    let mut b = vec![0; 0xa00];
    b[..2].copy_from_slice(b"MZ");
    w32(&mut b, 0x3c, 0x80);
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    let (machine, magic) = arch.headers();
    w16(&mut b, 0x84, machine);
    w16(&mut b, 0x86, 1);
    w16(&mut b, 0x96, 0x2000);
    let (sz, num, dirs) = if magic == 0x20b {
        (0xf0, 108, 112)
    } else {
        (0xe0, 92, 96)
    };
    w16(&mut b, 0x94, sz as u16);
    let opt = 0x98;
    w16(&mut b, opt, magic);
    w32(&mut b, opt + 60, 0x200);
    w32(&mut b, opt + num, 16);
    w32(&mut b, opt + dirs, 0x1000);
    w32(&mut b, opt + dirs + 4, 0x100);
    w32(&mut b, opt + dirs + 16, 0x1200);
    w32(&mut b, opt + dirs + 20, 0x80);
    let sec = opt + sz;
    w32(&mut b, sec + 12, 0x1000);
    w32(&mut b, sec + 16, 0x800);
    w32(&mut b, sec + 20, 0x200);
    w32(&mut b, sec + 36, 0x4000_0040); // readable initialized data
                                        // Export directory, tables, and strings.
    let e = 0x200;
    w32(&mut b, e + 12, 0x1060);
    w32(&mut b, e + 16, 1);
    w32(&mut b, e + 20, 1);
    w32(&mut b, e + 24, 1);
    w32(&mut b, e + 28, 0x1040);
    w32(&mut b, e + 32, 0x1044);
    w32(&mut b, e + 36, 0x1048);
    w32(&mut b, 0x240, 0x10a0);
    w32(&mut b, 0x244, 0x1070);
    strz(&mut b, 0x260, "dpnaddr.dll");
    strz(&mut b, 0x270, "DirectPlay8AddressCreate");
    strz(&mut b, 0x2a0, "dpnet.DirectPlay8Create");
    // Directory -> RT_VERSION -> ID 1 -> neutral language -> data entry.
    let r = 0x400;
    w16(&mut b, r + 14, 1);
    w32(&mut b, r + 16, 16);
    w32(&mut b, r + 20, 0x80000018);
    w16(&mut b, r + 0x18 + 14, 1);
    w32(&mut b, r + 0x28, 1);
    w32(&mut b, r + 0x2c, 0x80000030);
    w16(&mut b, r + 0x30 + 14, 1);
    w32(&mut b, r + 0x40, 0);
    w32(&mut b, r + 0x44, 0x48);
    w32(&mut b, r + 0x48, 0x1300);
    let table = version_block(
        "040904B0",
        1,
        &[],
        &[
            version_string("FileDescription", "Wine DpnAddr dll"),
            version_string("FileVersion", "5.3.2600.2180"),
            version_string("ProductVersion", "5.3.2600.2180"),
        ],
    );
    let info = version_block("StringFileInfo", 1, &[], &[table]);
    let mut fixed = vec![0; 52];
    w32(&mut fixed, 0, 0xfeef04bd);
    w32(&mut fixed, 4, 0x10000);
    w32(&mut fixed, 8, 0x50003);
    w32(&mut fixed, 12, 0x0a280884);
    w32(&mut fixed, 16, 0x50003);
    w32(&mut fixed, 20, 0x0a280884);
    w32(&mut fixed, 36, 2);
    let version = version_block("VS_VERSION_INFO", 0, &fixed, &[info]);
    w32(&mut b, r + 0x4c, version.len() as u32);
    b[0x500..0x500 + version.len()].copy_from_slice(&version);
    b
}

#[test]
fn audit_accepts_both_machines_and_rejects_bad_headers_tables_and_resources() {
    for arch in [pe::Arch::X64, pe::Arch::X86] {
        let valid = fixture(arch);
        pe::audit(&valid, arch).unwrap();
        let wrong = match arch {
            pe::Arch::X64 => pe::Arch::X86,
            pe::Arch::X86 => pe::Arch::X64,
        };
        assert!(pe::audit(&valid, wrong).is_err());
        for len in [0, 63, 128, 256, 512, 700, 0x500, 0x550] {
            assert!(
                pe::audit(&valid[..len], arch).is_err(),
                "accepted truncated {len}"
            );
        }
        let opt = 0x98;
        let dirs = if arch.headers().1 == 0x20b { 112 } else { 96 };
        let mut cases: Vec<(usize, u32)> = vec![
            (0x3c, u32::MAX),
            (opt + 16, 1),
            (opt + dirs + 8, 0x1234),
            (opt + dirs + 13 * 8, 0x1234),
            (opt + dirs, 0),
            (opt + dirs + 4, 0xffffffff),
            (0x210, 2),
            (0x214, 2),
            (0x218, 2),
            (0x240, 0x2000),
            (0x244, 0xffffffff),
            (0x448, 0xffffffff),
            (0x500 + 40, 0),
            (0x500 + 56, 0),
            (0x500 + 60, 0),
            (0x500 + 76, 1),
        ];
        for (off, val) in cases.drain(..) {
            let mut bad = valid.clone();
            w32(&mut bad, off, val);
            assert!(
                pe::audit(&bad, arch).is_err(),
                "accepted mutation {off:#x}={val:#x}"
            );
        }
        for (off, val) in [(0x248, 1), (0x400 + 16, 15), (0x500 + 2, 0)] {
            let mut bad = valid.clone();
            w16(&mut bad, off, val);
            assert!(pe::audit(&bad, arch).is_err(), "accepted mutation {off:#x}");
        }
        for off in [0x260, 0x270, 0x2a0, 0x500 + 92] {
            let mut bad = valid.clone();
            bad[off] ^= 1;
            assert!(pe::audit(&bad, arch).is_err(), "accepted mutation {off:#x}");
        }
        let mut unterminated = valid.clone();
        unterminated[0x2a0..0x300].fill(b'x');
        assert!(pe::audit(&unterminated, arch).is_err());
        // The expected strings still exist, but orphaning or corrupting their
        // actual hierarchy/value must not count as a valid version resource.
        for key in [
            "StringFileInfo",
            "040904B0",
            "FileDescription",
            "Wine DpnAddr dll",
        ] {
            let needle: Vec<u8> = key.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let pos = valid
                .windows(needle.len())
                .position(|w| w == needle)
                .unwrap();
            let mut bad = valid.clone();
            bad[pos] ^= 1;
            assert!(
                pe::audit(&bad, arch).is_err(),
                "accepted corrupt version {key}"
            );
        }
        let mut oversized_child = valid.clone();
        w16(&mut oversized_child, 0x500 + 92, u16::MAX);
        assert!(pe::audit(&oversized_child, arch).is_err());
    }
}

#[test]
fn audit_rejects_code_executable_sections_and_non_neutral_languages() {
    for arch in [pe::Arch::X64, pe::Arch::X86] {
        let valid = fixture(arch);
        pe::audit(&valid, arch).unwrap();
        let sec = 0x98
            + if arch.headers().1 == 0x20b {
                0xf0
            } else {
                0xe0
            };
        let mut bad = valid.clone();
        w32(&mut bad, 0x98 + 4, 1);
        assert!(pe::audit(&bad, arch).unwrap_err().contains("SizeOfCode"));
        for flag in [0x2000_0000, 0x20] {
            let mut bad = valid.clone();
            w32(&mut bad, sec + 36, 0x4000_0040 | flag);
            assert!(pe::audit(&bad, arch)
                .unwrap_err()
                .contains("executable or code section"));
        }
        let mut bad = valid.clone();
        w16(&mut bad, 0x86, 2);
        w32(&mut bad, sec + 40 + 36, 0x2000_0040);
        assert!(pe::audit(&bad, arch)
            .unwrap_err()
            .contains("executable or code section"));

        let mut bad = valid.clone();
        w32(&mut bad, 0x440, 0x0409);
        assert!(pe::audit(&bad, arch)
            .unwrap_err()
            .contains("requires neutral language"));
        let mut bad = valid.clone();
        // Move the data entry to make room for an additional language entry.
        bad.copy_within(0x448..0x458, 0x458);
        w16(&mut bad, 0x43e, 2);
        w32(&mut bad, 0x444, 0x58);
        w32(&mut bad, 0x448, 0x0409);
        w32(&mut bad, 0x44c, 0x58);
        assert!(pe::audit(&bad, arch)
            .unwrap_err()
            .contains("exactly one neutral language"));
    }
}

struct SourceFixture(PathBuf);
impl SourceFixture {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let target = root.join("target");
        let parent = target.join("dpnaddr-source-fixtures");
        for path in [&target, &parent] {
            match fs::create_dir(path) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => panic!("create {}: {e}", path.display()),
            }
            assert_eq!(
                path.canonicalize().unwrap(),
                *path,
                "directory escapes target"
            );
            assert!(path.is_dir(), "not a directory: {}", path.display());
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let leaf = parent.join(format!("{}-{nonce}", std::process::id()));
        fs::create_dir(&leaf).expect("create fresh fixture without overwriting");
        Self(leaf)
    }
}
impl Drop for SourceFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove fresh source fixture");
    }
}

#[test]
fn source_pin_is_checked_from_disk_without_preexisting_sources() {
    let fixture = SourceFixture::new();
    let directory = fixture.0.join("target/wine/dlls/dpnaddr");
    fs::create_dir_all(&directory).unwrap();
    for (name, contents) in [("dpnaddr.spec", SPEC), ("Makefile.in", MAKEFILE)] {
        let error = validate_sources_at(&fixture.0).unwrap_err();
        assert!(
            error.contains(&directory.join(name).display().to_string())
                && error.contains(WINE_PIN)
                && error.contains("individually"),
            "{error}"
        );
        fs::write(directory.join(name), contents).unwrap();
    }
    validate_sources_at(&fixture.0).unwrap();
    for (name, contents) in [("dpnaddr.spec", SPEC), ("Makefile.in", MAKEFILE)] {
        fs::write(directory.join(name), format!("{contents}# altered\n")).unwrap();
        let error = validate_sources_at(&fixture.0).unwrap_err();
        assert!(error.contains(name) && error.contains(WINE_PIN), "{error}");
        fs::write(directory.join(name), contents).unwrap();
    }
    validate_sources_at(&fixture.0).unwrap();
}

#[test]
fn evidence_is_independent_exact_and_diff_is_complete() {
    assert!(differences(EXPECTED, EXPECTED).is_empty());
    let diff = differences("a\nb\nc\n", "x\nb\ny\nextra\n");
    assert!(diff.contains("line 1") && diff.contains("line 3") && diff.contains("line 4"));
    assert!(!differences("a\n", "a").is_empty());
    assert!(EXPECTED.contains("name-is-target=1\nordinal-is-target=1\ntarget-owned-by-dpnet=1"));
    let x86 = Target::X86.expected_trace(Probe::Main);
    let x64 = Target::X64.expected_trace(Probe::Main);
    assert!(x86.contains("target-machine=014c\n"));
    assert!(x64.contains("target-machine=8664\n"));
    assert!(!differences(&x86, &x64).is_empty());
    for probe in [Probe::ColdName, Probe::ColdOrdinal] {
        let trace = Target::X86.expected_trace(probe);
        assert!(trace.contains("pre-load-target-absent=1\npost-load-target-absent=1\nforward-present=1\ntarget-autoloaded=1\ntarget-machine=014c\n"));
        assert!(trace.contains(
            "target-export-present=1\nforward-is-target=1\ntarget-owned-by-dpnet=1\ncomplete\n"
        ));
        assert!(!differences(
            &trace,
            &trace.replace("target-autoloaded=1", "target-autoloaded=0")
        )
        .is_empty());
    }
    assert_eq!(
        Target::X86.target_path(),
        "C:\\windows\\system32\\dpnet.dll"
    );
    let imports = "DLL Name: KERNEL32.dll\nDLL Name: VERSION.dll\n";
    assert!(no_static_import(imports).is_ok());
    assert!(no_static_import("").is_err());
    assert!(no_static_import("DLL Name: KERNEL32.dll\n").is_err());
    for name in ["dpnaddr.DLL", "DPNET.dll"] {
        assert!(no_static_import(&format!("{imports} DLL Name: {name}\n")).is_err());
    }
    let log =
        "loaded module: Z:\\tmp\\dpnaddr.dll\nloaded target: C:\\windows\\system32\\dpnet.dll\n";
    assert!(validate_loader(
        log,
        "Z:\\tmp\\dpnaddr.dll",
        "C:\\windows\\system32\\dpnet.dll"
    )
    .is_ok());
    assert!(validate_loader(
        log,
        "C:\\windows\\system32\\dpnaddr.dll",
        "C:\\windows\\system32\\dpnet.dll"
    )
    .is_err());
    assert!(validate_loader(
        &format!("{log}{log}"),
        "Z:\\tmp\\dpnaddr.dll",
        "C:\\windows\\system32\\dpnet.dll"
    )
    .is_err());
    assert!(validate_loader(
        &format!("{log}unhandled exception"),
        "Z:\\tmp\\dpnaddr.dll",
        "C:\\windows\\system32\\dpnet.dll"
    )
    .is_err());
}

#[test]
fn lane_paths_and_sandbox_command_are_explicit() {
    assert!(Target::parse(Some(OsStr::new("bogus"))).is_err());
    assert_eq!(
        Target::parse(None).unwrap().candidate(),
        "target/dpnaddr-runtime/dpnaddr.dll"
    );
    assert_eq!(
        Target::X86.candidate(),
        "target/dpnaddr-runtime/i686/dpnaddr.dll"
    );
    assert!(windows_path(Path::new("relative.dll")).is_err());
    assert!(windows_path(Path::new("/tmp/bad\n.dll")).is_err());
    let root = Path::new("/repo");
    let work = Path::new("/repo/target/session");
    assert_eq!(WINE, "/usr/bin/wine");
    let c = bounded(root, work, OsStr::new(WINE), "10s");
    assert_eq!(c.get_program(), "/usr/bin/timeout");
    let args: Vec<_> = c
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    for required in [
        "/usr/bin/bwrap",
        "--die-with-parent",
        "--unshare-user",
        "--disable-userns",
        "--unshare-net",
        "--ro-bind",
        "--cap-drop",
        "/tmp",
        "/run",
        "/dev/shm",
    ] {
        assert!(args.iter().any(|a| a == required), "missing {required}");
    }
    assert!(args.windows(2).any(|pair| pair == ["--chdir", "/repo"]));
    let env: Vec<_> = c.get_envs().collect();
    assert!(env
        .iter()
        .any(|(k, v)| *k == "PWD" && *v == Some(root.as_os_str())));
    assert!(env
        .iter()
        .any(|(k, v)| *k == "PATH" && *v == Some(OsStr::new("/usr/bin:/bin"))));
    for key in ["LD_PRELOAD", "LD_LIBRARY_PATH", "DISPLAY", "WINEPREFIX"] {
        assert!(!env.iter().any(|(k, _)| *k == key));
    }
    assert!(env
        .iter()
        .any(|(k, v)| *k == "HOME" && *v == Some(OsStr::new("/repo/target/session/home"))));
    for (native, expected) in [(true, "dpnaddr=n;dpnet=b"), (false, "dpnaddr=b;dpnet=b")] {
        let session = Session {
            root,
            work: work.into(),
            server: OsStr::new("/usr/bin/wineserver"),
            native,
            active: false,
        };
        let command = session.command(OsStr::new("/usr/bin/wine"), "10s");
        assert!(command
            .get_envs()
            .any(|(k, v)| k == "WINEDLLOVERRIDES" && v == Some(OsStr::new(expected))));
        assert!(command.get_envs().any(
            |(k, v)| k == "WINEPREFIX" && v == Some(OsStr::new("/repo/target/session/prefix"))
        ));
    }
    assert_eq!(Target::X86.builtin(), "C:\\windows\\syswow64\\dpnaddr.dll");
}
