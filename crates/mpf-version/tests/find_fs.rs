//! Filesystem-backed `VerFindFileA/W` from `dlls/kernelbase/version.c`.
//!
//! Uses `StdFs` with temporary directories. On Unix the paths are native
//! (`/`-separated); the wide entry points convert UTF-16 to UTF-8 and back.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use mpf_version::{
    ver_find_file_a_fs, ver_find_file_w_fs, StdFs, VerFindFileFsResult, VFFF_ISSHAREDFILE,
    VFF_BUFFTOOSMALL, VFF_CURNEDEST,
};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Dir {
    path: PathBuf,
}

impl Dir {
    fn new(name: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-artifacts/version-find")
            .join(format!("{}-{}-{}", name, std::process::id(), unique));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.path.join(name);
        fs::write(&path, b"x").expect("create file");
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_a(
    fs: &mut StdFs,
    flags: u32,
    filename: &[u8],
    windows: &[u8],
    system: &[u8],
    app: Option<&[u8]>,
    cur_cap: usize,
    dest_cap: usize,
) -> (VerFindFileFsResult, Vec<u8>, Vec<u8>, u32, u32) {
    let mut cur = vec![0u8; cur_cap];
    let mut dest = vec![0u8; dest_cap];
    let mut cur_len = cur_cap as u32;
    let mut dest_len = dest_cap as u32;
    let result = ver_find_file_a_fs(
        fs,
        flags,
        Some(filename),
        windows,
        system,
        app,
        Some(cur.as_mut_slice()),
        &mut cur_len,
        Some(dest.as_mut_slice()),
        &mut dest_len,
    );
    (result, cur, dest, cur_len, dest_len)
}

#[test]
fn non_shared_prefers_app_then_windows_then_system() {
    let root = Dir::new("non-shared");
    let app = root.path.join("app");
    let windows = root.path.join("windows");
    let system = root.path.join("system");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&windows).unwrap();
    fs::create_dir_all(&system).unwrap();
    let app_b = app.to_string_lossy().into_owned().into_bytes();
    let windows_b = windows.to_string_lossy().into_owned().into_bytes();
    let system_b = system.to_string_lossy().into_owned().into_bytes();

    let mut fs = StdFs::default();
    let (result, cur, dest, cur_len, dest_len) = run_a(
        &mut fs,
        0,
        b"file.dll",
        &windows_b,
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, b"");
    assert_eq!(result.destination_dir, app_b.as_slice());
    assert_eq!(result.flags, VFF_CURNEDEST);
    assert_eq!(cur, vec![0u8; 512]);
    let expected_dest: Vec<u8> = app_b.iter().copied().chain([0]).collect();
    assert_eq!(&dest[..expected_dest.len()], &expected_dest[..]);
    assert!(dest[expected_dest.len()..].iter().all(|&byte| byte == 0));
    assert_eq!(cur_len, 1);
    assert_eq!(dest_len, app_b.len() as u32 + 1);

    root.file("app/file.dll");
    let (result, _, _, _, _) = run_a(
        &mut fs,
        0,
        b"file.dll",
        &windows_b,
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, app_b.as_slice());
    assert_eq!(result.flags, 0);

    fs::remove_file(app.join("file.dll")).unwrap();
    root.file("windows/file.dll");
    let mut fs2 = StdFs::default();
    let (result, _, _, _, _) = run_a(
        &mut fs2,
        0,
        b"file.dll",
        &windows_b,
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, windows_b.as_slice());
    assert_eq!(result.flags, VFF_CURNEDEST);

    fs::remove_file(windows.join("file.dll")).unwrap();
    root.file("system/file.dll");
    let mut fs3 = StdFs::default();
    let (result, _, _, _, _) = run_a(
        &mut fs3,
        0,
        b"file.dll",
        &windows_b,
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, system_b.as_slice());
    assert_eq!(result.flags, VFF_CURNEDEST);
}

#[test]
fn shared_defaults_to_system_and_flags_app_only() {
    let root = Dir::new("shared");
    let app = root.path.join("app");
    let system = root.path.join("system");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&system).unwrap();
    let app_b = app.to_string_lossy().into_owned().into_bytes();
    let system_b = system.to_string_lossy().into_owned().into_bytes();

    let mut fs = StdFs::default();
    let (result, _, _, _, _) = run_a(
        &mut fs,
        VFFF_ISSHAREDFILE,
        b"file.dll",
        b"",
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, b"");
    assert_eq!(result.destination_dir, system_b.as_slice());
    assert_eq!(result.flags, VFF_CURNEDEST);

    root.file("app/file.dll");
    let (result, _, _, _, _) = run_a(
        &mut fs,
        VFFF_ISSHAREDFILE,
        b"file.dll",
        b"",
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, app_b.as_slice());
    assert_eq!(result.flags, VFF_CURNEDEST);

    root.file("system/file.dll");
    let mut fs2 = StdFs::default();
    let (result, _, _, _, _) = run_a(
        &mut fs2,
        VFFF_ISSHAREDFILE,
        b"file.dll",
        b"",
        &system_b,
        Some(&app_b),
        512,
        512,
    );
    assert_eq!(result.current_dir, system_b.as_slice());
    assert_eq!(result.flags, 0);
}

#[test]
fn buffer_too_small_reports_required_length() {
    let root = Dir::new("buffer");
    let app = root.path.join("app");
    fs::create_dir_all(&app).unwrap();
    let app_b = app.to_string_lossy().into_owned().into_bytes();
    let mut fs = StdFs::default();
    let (result, cur, dest, cur_len, dest_len) =
        run_a(&mut fs, 0, b"missing.dll", b"", b"", Some(&app_b), 4, 4);
    assert_eq!(result.flags, VFF_CURNEDEST | VFF_BUFFTOOSMALL);
    assert_eq!(cur_len, 1);
    assert_eq!(dest_len, app_b.len() as u32 + 1);
    assert_eq!(cur, vec![0u8; 4]);
    assert_eq!(&dest[..3], &app_b[..3]);
    assert_eq!(dest[3], 0);
}

#[test]
fn wide_entry_point_matches_ansi() {
    let root = Dir::new("wide");
    let app = root.path.join("app");
    let system = root.path.join("system");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&system).unwrap();
    root.file("app/file.dll");
    let app_w: Vec<u16> = app.to_string_lossy().encode_utf16().collect();
    let system_w: Vec<u16> = system.to_string_lossy().encode_utf16().collect();
    let name_w: Vec<u16> = std::str::from_utf8(b"file.dll")
        .unwrap()
        .encode_utf16()
        .collect();

    let mut fs = StdFs::default();
    let mut cur = vec![0u16; 512];
    let mut dest = vec![0u16; 512];
    let mut cur_len = 512;
    let mut dest_len = 512;
    let result = ver_find_file_w_fs(
        &mut fs,
        0,
        Some(&name_w),
        &[],
        &system_w,
        Some(&app_w),
        Some(cur.as_mut_slice()),
        &mut cur_len,
        Some(dest.as_mut_slice()),
        &mut dest_len,
    );
    assert_eq!(result.current_dir, app.to_string_lossy().as_bytes());
    assert_eq!(result.flags, 0);
    assert_eq!(cur_len, app_w.len() as u32 + 1);
    assert_eq!(dest_len, app_w.len() as u32 + 1);
    let expected: Vec<u16> = app_w.iter().copied().chain([0]).collect();
    assert_eq!(&cur[..expected.len()], &expected[..]);
    assert!(cur.iter().skip(expected.len()).all(|&unit| unit == 0));
}
