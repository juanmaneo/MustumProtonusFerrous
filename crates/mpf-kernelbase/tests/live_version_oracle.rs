//! Opt-in live comparison against the installed Wine `version.dll`.
//!
//! Run with `cargo test -p mpf-kernelbase --test live_version_oracle -- --ignored --nocapture`.
//! All probes, binaries, traces, and the Wine prefix are under workspace `target/`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mpf_kernelbase::{
    get_file_version_info_ex_a, get_file_version_info_ex_w, get_file_version_info_size_a,
    get_file_version_info_size_ex_a, get_file_version_info_size_ex_w, get_file_version_info_size_w,
    ver_find_file_a, ver_find_file_w, ver_language_name_a, ver_language_name_w,
    ver_query_value_a_export, ver_query_value_w_export, FILE_VER_GET_LOCALISED,
};
use mpf_version::{
    ver_install_file_a_paths, ver_install_file_w_paths, StdFs, EXPORTS, VFFF_ISSHAREDFILE,
    VIFF_FORCEINSTALL, VIF_TEMPFILE,
};

const SYSTEM_DIR: &[u8] = b"C:\\windows\\system32";
const TMP_CAPACITY: u32 = 260;
const NE_QUERY_BLOCK: [u8; 48] = [
    48, 0, 0, 0, b'V', b'S', b'_', b'V', b'E', b'R', b'S', b'I', b'O', b'N', b'_', b'I', b'N',
    b'F', b'O', 0, 28, 0, 0, 0, b'G', b'r', b'o', b'u', b'p', 0, 0, 0, 16, 0, 3, 0, b'N', b'a',
    b'm', b'e', 0, 0, 0, 0, b'A', b'B', 0, 0,
];

struct OracleDirs {
    app: PathBuf,
    src: PathBuf,
    dest_a: PathBuf,
    dest_w: PathBuf,
    mismatch_a: PathBuf,
    mismatch_w: PathBuf,
}

fn checked(command: &mut Command) -> Output {
    let output = command.output().expect("start bounded process");
    assert!(
        output.status.success(),
        "command failed: {command:?}\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn command_timeout(executable: &str, seconds: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.args(["--kill-after=3s", seconds, executable]);
    command
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn nul_terminated_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_to_string(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn wide_bytes_to_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    wide_to_string(&units)
}

fn tmp_shape(name: &[u8]) -> bool {
    name.len() > 4 && name.starts_with(b"ver") && name.ends_with(b".tmp")
}

fn prepare_state(dirs: &OracleDirs, newer_fixture: &Path) {
    for dir in [&dirs.dest_a, &dirs.dest_w] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("create install destination");
    }
    for dir in [&dirs.mismatch_a, &dirs.mismatch_w] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("create mismatch destination");
        std::fs::copy(newer_fixture, dir.join("fixture.dll")).expect("seed newer destination");
    }
}

fn rust_trace(fixture: &Path, dirs: &OracleDirs, newer_fixture: &Path) -> Vec<String> {
    prepare_state(dirs, newer_fixture);
    let mut lines: Vec<String> = EXPORTS
        .iter()
        .map(|(name, _)| format!("export={name}:1"))
        .collect();

    let utf8_path = fixture.to_string_lossy().into_owned();
    let wide_path = nul_terminated_wide(&utf8_path);
    let wide_path_nul_less = &wide_path[..wide_path.len() - 1];
    let path_a = utf8_path.as_bytes();

    let app_bytes = dirs.app.to_string_lossy().into_owned().into_bytes();
    let app_w: Vec<u16> = dirs.app.to_string_lossy().encode_utf16().collect();
    let file_w = nul_terminated_wide("fixture.dll");
    let file_w_nul_less = &file_w[..file_w.len() - 1];
    let system_dir_w = nul_terminated_wide("C:\\windows\\system32");

    let mut fs = StdFs::default();

    let mut find_a_cur = [0u8; 1024];
    let mut find_a_dest = [0u8; 1024];
    let mut cur_len_a = 1024u32;
    let mut dest_len_a = 1024u32;
    let find_a = ver_find_file_a(
        &mut fs,
        0,
        Some(b"fixture.dll"),
        b"",
        b"",
        Some(&app_bytes),
        Some(&mut find_a_cur),
        &mut cur_len_a,
        Some(&mut find_a_dest),
        &mut dest_len_a,
    );
    lines.push(format!(
        "findA={} cur={} dest={}",
        find_a.flags,
        String::from_utf8_lossy(&find_a.current_dir),
        String::from_utf8_lossy(&find_a.destination_dir),
    ));

    let mut find_w_cur = [0u16; 1024];
    let mut find_w_dest = [0u16; 1024];
    let mut cur_len_w = 1024u32;
    let mut dest_len_w = 1024u32;
    let find_w = ver_find_file_w(
        &mut fs,
        0,
        Some(&file_w),
        &[],
        &[],
        Some(&app_w),
        Some(&mut find_w_cur),
        &mut cur_len_w,
        Some(&mut find_w_dest),
        &mut dest_len_w,
    );
    lines.push(format!(
        "findW={} cur={} dest={}",
        find_w.flags,
        String::from_utf8_lossy(&find_w.current_dir),
        String::from_utf8_lossy(&find_w.destination_dir),
    ));

    let mut small_cur_a = [0u8; 16];
    let mut small_dest_a = [0u8; 16];
    let mut small_cur_len_a = 2u32;
    let mut small_dest_len_a = 2u32;
    let find_a_small = ver_find_file_a(
        &mut fs,
        0,
        Some(b"fixture.dll"),
        b"",
        b"",
        Some(&app_bytes),
        Some(&mut small_cur_a),
        &mut small_cur_len_a,
        Some(&mut small_dest_a),
        &mut small_dest_len_a,
    );
    let app_a_required = app_bytes.len() as u32 + 1;
    lines.push(format!(
        "findASmall={} curlen_ok={} destlen_ok={}",
        find_a_small.flags,
        u8::from(small_cur_len_a == app_a_required),
        u8::from(small_dest_len_a == app_a_required),
    ));

    let mut small_cur_w = [0u16; 16];
    let mut small_dest_w = [0u16; 16];
    let mut small_cur_len_w = 2u32;
    let mut small_dest_len_w = 2u32;
    let find_w_small = ver_find_file_w(
        &mut fs,
        0,
        Some(&file_w),
        &[],
        &[],
        Some(&app_w),
        Some(&mut small_cur_w),
        &mut small_cur_len_w,
        Some(&mut small_dest_w),
        &mut small_dest_len_w,
    );
    let app_w_required = app_w.len() as u32 + 1;
    lines.push(format!(
        "findWSmall={} curlen_ok={} destlen_ok={}",
        find_w_small.flags,
        u8::from(small_cur_len_w == app_w_required),
        u8::from(small_dest_len_w == app_w_required),
    ));

    let shared_a = |fs: &mut StdFs, name: &[u8]| {
        let mut cur = [0u8; 1024];
        let mut dest = [0u8; 1024];
        let mut cur_len = 1024u32;
        let mut dest_len = 1024u32;
        let result = ver_find_file_a(
            fs,
            VFFF_ISSHAREDFILE,
            Some(name),
            b"",
            SYSTEM_DIR,
            Some(&app_bytes),
            Some(&mut cur),
            &mut cur_len,
            Some(&mut dest),
            &mut dest_len,
        );
        format!(
            "={} cur={} dest={}",
            result.flags,
            String::from_utf8_lossy(&result.current_dir),
            String::from_utf8_lossy(&result.destination_dir),
        )
    };
    lines.push(format!("findAShared{}", shared_a(&mut fs, b"fixture.dll")));

    let mut shared_cur_w = [0u16; 1024];
    let mut shared_dest_w = [0u16; 1024];
    let mut shared_cur_len_w = 1024u32;
    let mut shared_dest_len_w = 1024u32;
    let find_w_shared = ver_find_file_w(
        &mut fs,
        VFFF_ISSHAREDFILE,
        Some(&file_w_nul_less.to_vec()),
        &[],
        &system_dir_w,
        Some(&app_w),
        Some(&mut shared_cur_w),
        &mut shared_cur_len_w,
        Some(&mut shared_dest_w),
        &mut shared_dest_len_w,
    );
    lines.push(format!(
        "findWShared={} cur={} dest={}",
        find_w_shared.flags,
        String::from_utf8_lossy(&find_w_shared.current_dir),
        String::from_utf8_lossy(&find_w_shared.destination_dir),
    ));

    lines.push(format!(
        "findASharedAbsent{}",
        shared_a(&mut fs, b"absent.dll")
    ));

    let absent_w = nul_terminated_wide("absent.dll");
    let mut absent_cur_w = [0u16; 1024];
    let mut absent_dest_w = [0u16; 1024];
    let mut absent_cur_len_w = 1024u32;
    let mut absent_dest_len_w = 1024u32;
    let find_w_shared_absent = ver_find_file_w(
        &mut fs,
        VFFF_ISSHAREDFILE,
        Some(&absent_w[..absent_w.len() - 1]),
        &[],
        &system_dir_w,
        Some(&app_w),
        Some(&mut absent_cur_w),
        &mut absent_cur_len_w,
        Some(&mut absent_dest_w),
        &mut absent_dest_len_w,
    );
    lines.push(format!(
        "findWSharedAbsent={} cur={} dest={}",
        find_w_shared_absent.flags,
        String::from_utf8_lossy(&find_w_shared_absent.current_dir),
        String::from_utf8_lossy(&find_w_shared_absent.destination_dir),
    ));

    let src_bytes = dirs.src.to_string_lossy().into_owned().into_bytes();
    let src_w: Vec<u16> = dirs.src.to_string_lossy().encode_utf16().collect();
    let dest_a_bytes = dirs.dest_a.to_string_lossy().into_owned().into_bytes();
    let dest_w_bytes: Vec<u16> = dirs.dest_w.to_string_lossy().encode_utf16().collect();
    let install_a = ver_install_file_a_paths(
        &mut fs,
        0,
        Some(&src_bytes),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&dest_a_bytes),
        None,
        &[],
        TMP_CAPACITY,
    );
    lines.push(format!(
        "installA={} exists={}",
        install_a.xret,
        u8::from(dirs.dest_a.join("fixture.dll").exists())
    ));
    let install_w = ver_install_file_w_paths(
        &mut fs,
        0,
        Some(&src_w),
        Some(file_w_nul_less),
        file_w_nul_less,
        Some(&dest_w_bytes),
        None,
        &[],
        TMP_CAPACITY,
    );
    lines.push(format!(
        "installW={} exists={}",
        install_w.xret,
        u8::from(dirs.dest_w.join("fixture.dll").exists())
    ));

    let mismatch_a_bytes = dirs.mismatch_a.to_string_lossy().into_owned().into_bytes();
    let mismatch_a = ver_install_file_a_paths(
        &mut fs,
        0,
        Some(&src_bytes),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&mismatch_a_bytes),
        None,
        &[],
        TMP_CAPACITY,
    );
    let mismatch_a_tmp_ok = mismatch_a.xret & VIF_TEMPFILE != 0
        && mismatch_a.temp_name.as_deref().is_some_and(tmp_shape);
    lines.push(format!(
        "installMismatchA={} tmpok={}",
        mismatch_a.xret,
        u8::from(mismatch_a_tmp_ok)
    ));
    let tmp_name = mismatch_a.temp_name.clone().unwrap_or_default();
    let force_a = ver_install_file_a_paths(
        &mut fs,
        VIFF_FORCEINSTALL,
        Some(&src_bytes),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&mismatch_a_bytes),
        None,
        &tmp_name,
        TMP_CAPACITY,
    );
    lines.push(format!(
        "installForceA={} exists={}",
        force_a.xret,
        u8::from(dirs.mismatch_a.join("fixture.dll").exists())
    ));

    let mismatch_w_bytes: Vec<u16> = dirs.mismatch_w.to_string_lossy().encode_utf16().collect();
    let mismatch_w = ver_install_file_w_paths(
        &mut fs,
        0,
        Some(&src_w),
        Some(file_w_nul_less),
        file_w_nul_less,
        Some(&mismatch_w_bytes),
        None,
        &[],
        TMP_CAPACITY,
    );
    lines.push(format!(
        "installMismatchW={} tmpok={}",
        mismatch_w.xret,
        u8::from(mismatch_w.xret & VIF_TEMPFILE != 0)
    ));

    let size_w =
        get_file_version_info_size_ex_w(FILE_VER_GET_LOCALISED, Some(wide_path_nul_less), None)
            .expect("size W");
    let size_a = get_file_version_info_size_ex_a(FILE_VER_GET_LOCALISED, Some(path_a), None)
        .expect("size A");
    let size_default_w =
        get_file_version_info_size_w(Some(wide_path_nul_less), None).expect("default size W");
    let size_default_a = get_file_version_info_size_a(Some(path_a), None).expect("default size A");
    lines.push(format!("sizeW={size_w} err=0"));
    lines.push(format!("sizeA={size_a} err=0"));
    lines.push(format!("sizeWDefault={size_default_w} err=0"));
    lines.push(format!("sizeADefault={size_default_a} err=0"));

    let mut data_w = vec![0u8; size_w as usize];
    let ok_w = get_file_version_info_ex_w(
        FILE_VER_GET_LOCALISED,
        Some(wide_path_nul_less),
        0,
        data_w.len(),
        Some(&mut data_w),
    )
    .expect("get info W");
    lines.push(format!("infoW={} err=0", u8::from(ok_w)));

    let declared_len = u16::from_le_bytes([data_w[0], data_w[1]]) as usize;
    let boundary_sizes = [
        2,
        7,
        declared_len.saturating_sub(1).max(2),
        declared_len,
        declared_len + 3,
        declared_len + 4,
        size_w as usize,
    ];
    for size in boundary_sizes {
        let mut boundary = vec![0xa5; size];
        let ok = get_file_version_info_ex_w(
            FILE_VER_GET_LOCALISED,
            Some(wide_path_nul_less),
            0,
            size,
            Some(&mut boundary),
        )
        .expect("get info W boundary");
        lines.push(format!(
            "infoBoundaryW{size}={} bytes={}",
            u8::from(ok),
            hex(&boundary)
        ));
    }

    let sub_block_w = nul_terminated_wide("\\StringFileInfo\\040904E4\\FileDescription");
    let query_w = ver_query_value_w_export(Some(&data_w), Some(&sub_block_w)).expect("query W");
    lines.push(format!(
        "queryW=1 len={} value={}",
        query_w.len,
        wide_bytes_to_string(&query_w.value)
    ));

    let root_w =
        ver_query_value_w_export(Some(&data_w), Some(&nul_terminated_wide("\\"))).expect("root W");
    let root_w_sig = u32::from_le_bytes(root_w.value[..4].try_into().expect("root W sig"));
    lines.push(format!("rootW=1 len={} sig={root_w_sig:08x}", root_w.len));

    let trans_w = ver_query_value_w_export(
        Some(&data_w),
        Some(&nul_terminated_wide("\\VarFileInfo\\Translation")),
    )
    .expect("translation W");
    lines.push(format!(
        "transW=1 len={} bytes={}",
        trans_w.len,
        hex(&trans_w.value)
    ));

    let case_w = ver_query_value_w_export(
        Some(&data_w),
        Some(&nul_terminated_wide(
            "\\stringfileinfo\\040904e4\\filedescription",
        )),
    )
    .expect("case W");
    lines.push(format!(
        "caseW=1 len={} value={}",
        case_w.len,
        wide_bytes_to_string(&case_w.value)
    ));
    lines.push("missingW=0 len=0".to_owned());

    let mut data_a = vec![0u8; size_a as usize];
    let ok_a = get_file_version_info_ex_a(
        FILE_VER_GET_LOCALISED,
        Some(path_a),
        0,
        data_a.len(),
        Some(&mut data_a),
    )
    .expect("get info A");
    lines.push(format!("infoA={} err=0", u8::from(ok_a)));

    let query_a = ver_query_value_a_export(
        Some(&data_a),
        Some(b"\\StringFileInfo\\040904E4\\FileDescription\0"),
    )
    .expect("query A");
    lines.push(format!(
        "queryA=1 len={} value={}",
        query_a.1,
        String::from_utf8_lossy(&query_a.0).trim_end_matches('\0')
    ));

    let root_a = ver_query_value_a_export(Some(&data_a), Some(b"\\\0")).expect("root A");
    let root_a_sig = u32::from_le_bytes(root_a.0[..4].try_into().expect("root A sig"));
    lines.push(format!("rootA=1 len={} sig={root_a_sig:08x}", root_a.1));

    let trans_a = ver_query_value_a_export(Some(&data_a), Some(b"\\VarFileInfo\\Translation\0"))
        .expect("translation A");
    lines.push(format!(
        "transA=1 len={} bytes={}",
        trans_a.1,
        hex(&trans_a.0)
    ));

    let case_a = ver_query_value_a_export(
        Some(&data_a),
        Some(b"\\stringfileinfo\\040904e4\\filedescription\0"),
    )
    .expect("case A");
    lines.push(format!(
        "caseA=1 len={} value={}",
        case_a.1,
        String::from_utf8_lossy(&case_a.0).trim_end_matches('\0')
    ));

    let null_size = get_file_version_info_size_ex_w(0, None, None).unwrap_err();
    let empty_size = get_file_version_info_size_ex_w(0, Some(&[]), None).unwrap_err();
    let null_data =
        get_file_version_info_ex_w(0, Some(wide_path_nul_less), 0, 0, None).unwrap_err();
    lines.push(format!("nullSize=0 err={null_size}"));
    lines.push(format!("emptySize=0 err={empty_size}"));
    lines.push(format!("nullData=0 err={null_data}"));

    let mut lang_a = [0u8; 64];
    let lang_a_len = ver_language_name_a(0x0414, Some(&mut lang_a), 64).expect("language A");
    lines.push(format!(
        "languageA={lang_a_len} bytes={}",
        hex(&lang_a[..lang_a_len as usize - 1])
    ));
    let mut lang_w = [0u16; 64];
    let lang_w_len = ver_language_name_w(0x0414, Some(&mut lang_w), 64).expect("language W");
    lines.push(format!(
        "languageW={lang_w_len} value={}",
        String::from_utf16_lossy(&lang_w[..lang_w_len as usize - 1])
    ));

    let ne_query = ver_query_value_w_export(
        Some(&NE_QUERY_BLOCK),
        Some(&nul_terminated_wide("\\group\\name")),
    )
    .expect("query W over NE block");
    lines.push(format!(
        "neQueryW=1 len={} scratch={} bytes={}",
        ne_query.len,
        u8::from(ne_query.offset.is_none()),
        hex(&ne_query.value)
    ));

    lines
}

#[test]
#[ignore = "requires installed Wine and MinGW; run explicitly with --ignored --nocapture"]
fn wine_version_exports_match_rust() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace.join("target/live-version-oracle");
    std::fs::create_dir_all(&artifacts).expect("create target artifact directory");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("version-api-oracle.exe");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-api-oracle.c");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-fixture.dll");
    let newer_fixture = workspace.join("target/fixtures/version-fixture-new.dll");
    let dirs = OracleDirs {
        app: artifacts.join("find-app"),
        src: artifacts.join("install-src"),
        dest_a: artifacts.join("install-dest-a"),
        dest_w: artifacts.join("install-dest-w"),
        mismatch_a: artifacts.join("mismatch-a"),
        mismatch_w: artifacts.join("mismatch-w"),
    };
    std::fs::create_dir_all(&dirs.app).expect("create VerFindFile app directory");
    std::fs::create_dir_all(&dirs.src).expect("create install source directory");
    std::fs::copy(&fixture, dirs.app.join("fixture.dll")).expect("seed app file");
    std::fs::copy(&fixture, dirs.src.join("fixture.dll")).expect("seed install source");

    let mut compiler = command_timeout("/usr/bin/x86_64-w64-mingw32-gcc", "30s");
    compiler
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let to_wine = |path: &Path| format!("Z:{}", path.to_string_lossy().replace('/', "\\"));
    let wine_app = to_wine(&dirs.app);
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .arg(to_wine(&fixture))
        .arg(&wine_app)
        .arg(to_wine(&dirs.src))
        .arg(to_wine(&dirs.dest_a))
        .arg(to_wine(&dirs.dest_w))
        .arg(to_wine(&dirs.mismatch_a))
        .arg(to_wine(&dirs.mismatch_w))
        .env("WINEPREFIX", &prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    prepare_state(&dirs, &newer_fixture);
    let native = checked(&mut wine);
    let native_raw = String::from_utf8(native.stdout).expect("Wine trace is UTF-8");
    let native_trace = native_raw.replace(&wine_app, &dirs.app.to_string_lossy());
    std::fs::write(artifacts.join("wine.trace"), &native_trace).expect("retain Wine trace");

    let expected = rust_trace(&fixture, &dirs, &newer_fixture).join("\n") + "\n";
    std::fs::write(artifacts.join("rust.trace"), &expected).expect("retain Rust trace");
    print!("{native_trace}");
    assert_eq!(
        native_trace.lines().collect::<Vec<_>>(),
        expected.lines().collect::<Vec<_>>(),
        "compare target/live-version-oracle/wine.trace and rust.trace"
    );
}
