//! `StdFs` path-backed `VerInstallFileA/W` smoke tests. Test artifacts stay in
//! the workspace target directory; the source fixture carries a PE version resource.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use mpf_version::{
    ver_install_file_a_paths, ver_install_file_w_paths, StdFs, VersionFileSystem,
    VIFF_FORCEINSTALL, VIF_BUFFTOOSMALL, VIF_CANNOTREADSRC, VIF_MISMATCH, VIF_SRCOLD, VIF_TEMPFILE,
};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-artifacts/version-install")
            .join(format!(
                "{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test directory under target");
        Self(path)
    }

    fn child(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn source_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../mpf-kernelbase/tests/data/version-fixture.dll")
}

#[test]
fn ansi_install_copies_a_real_pe_with_std_fs() {
    let root = TestDir::new();
    let src = root.child("source");
    let dest = root.child("destination");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dest).unwrap();
    let source_path = src.join("fixture.dll");
    let dest_path = dest.join("fixture.dll");
    fs::copy(source_fixture(), &source_path).expect("copy source fixture");

    let src_dir = src.to_string_lossy().into_owned().into_bytes();
    let dest_dir = dest.to_string_lossy().into_owned().into_bytes();
    let mut fs = StdFs;
    let result = ver_install_file_a_paths(
        &mut fs,
        0,
        Some(&src_dir),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&dest_dir),
        None,
        b"",
        260,
    );

    assert_eq!(result.xret, 0);
    assert!(result.temp_name.is_none());
    assert_eq!(fs::read(dest_path).unwrap(), fs::read(source_path).unwrap());
}

#[test]
fn wide_install_uses_the_same_filesystem_flow() {
    let root = TestDir::new();
    let src = root.child("source");
    let dest = root.child("destination");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dest).unwrap();
    let source_path = src.join("fixture.dll");
    let dest_path = dest.join("fixture.dll");
    fs::copy(source_fixture(), &source_path).expect("copy source fixture");

    let src_dir: Vec<u16> = src.to_string_lossy().encode_utf16().collect();
    let dest_dir: Vec<u16> = dest.to_string_lossy().encode_utf16().collect();
    let name: Vec<u16> = "fixture.dll".encode_utf16().collect();
    let mut fs = StdFs;
    let result = ver_install_file_w_paths(
        &mut fs,
        0,
        Some(&src_dir),
        Some(&name),
        &name,
        Some(&dest_dir),
        None,
        &[],
        260,
    );

    assert_eq!(result.xret, 0);
    assert_eq!(result.tmpfilelen, 260);
    assert_eq!(fs::read(dest_path).unwrap(), fs::read(source_path).unwrap());
}

#[test]
fn lz_copy_expands_a_compressed_twin_and_returns_the_expanded_length() {
    let root = TestDir::new();
    let src = root.child("source");
    fs::create_dir_all(&src).unwrap();
    let source_path = src.join("fixture.dll");
    let compressed_path = src.join("fixture.dl_");
    let dest_path = root.child("expanded.dll");

    let mut compressed = b"SZDD\x88\xf0\x27\x33Al".to_vec();
    compressed.extend_from_slice(&3u32.to_le_bytes());
    compressed.extend_from_slice(&[0x07, b'a', b'b', b'c']);
    fs::write(compressed_path, compressed).expect("write compressed twin");

    let source = source_path.to_string_lossy().into_owned().into_bytes();
    let dest = dest_path.to_string_lossy().into_owned().into_bytes();
    let mut fs = StdFs;

    assert!(fs.can_open_source(&source));
    assert_eq!(fs.lz_copy(&source, &dest), 3);
    assert_eq!(fs::read(dest_path).unwrap(), b"abc");
}

#[test]
fn mismatch_temp_name_uses_wine_tail_and_force_reuses_it() {
    let root = TestDir::new();
    let src = root.child("source");
    let dest = root.child("destination");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dest).unwrap();
    let source_path = src.join("fixture.dll");
    let dest_path = dest.join("fixture.dll");
    fs::write(&source_path, b"original").unwrap();
    fs::copy(source_fixture(), &dest_path).unwrap();
    let src_dir = src.to_string_lossy().into_owned().into_bytes();
    let dest_dir = dest.to_string_lossy().into_owned().into_bytes();

    let install = |fs: &mut StdFs, flags, name: &[u8], capacity| {
        ver_install_file_a_paths(
            fs,
            flags,
            Some(&src_dir),
            Some(b"fixture.dll"),
            b"fixture.dll",
            Some(&dest_dir),
            None,
            name,
            capacity,
        )
    };
    let mut fs = StdFs;
    let too_small = install(&mut fs, 0, b"", 8);
    assert_eq!(too_small.xret, VIF_MISMATCH | VIF_SRCOLD | VIF_BUFFTOOSMALL);
    assert!(!dest.join("ver1.tmp").exists());

    // Wine tests strlen(tail), not strlen(tail) + 1, before strcpy.
    let mismatch = install(&mut fs, 0, b"", 9);
    assert_eq!(mismatch.xret, VIF_MISMATCH | VIF_SRCOLD | VIF_TEMPFILE);
    assert_eq!(mismatch.temp_name.as_deref(), Some(&b"\\ver1.tmp"[..]));
    assert_eq!(mismatch.tmpfilelen, 10);
    assert_eq!(fs::read(dest.join("ver1.tmp")).unwrap(), b"original");

    fs::write(&source_path, b"changed").unwrap();
    let force = install(
        &mut fs,
        VIFF_FORCEINSTALL,
        mismatch.temp_name.as_deref().unwrap(),
        mismatch.tmpfilelen,
    );
    assert_eq!(force.xret, 0);
    assert_eq!(fs::read(dest_path).unwrap(), b"original");
    assert!(!dest.join("ver1.tmp").exists());
}

#[test]
fn missing_source_returns_the_reference_vif_bit() {
    let root = TestDir::new();
    let src = root.child("missing");
    let dest = root.child("destination");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dest).unwrap();
    let src_dir = src.to_string_lossy().into_owned().into_bytes();
    let dest_dir = dest.to_string_lossy().into_owned().into_bytes();
    let mut fs = StdFs;
    let result = ver_install_file_a_paths(
        &mut fs,
        0,
        Some(&src_dir),
        Some(b"missing.dll"),
        b"missing.dll",
        Some(&dest_dir),
        None,
        b"",
        260,
    );
    assert_eq!(result.xret, VIF_CANNOTREADSRC);
}
