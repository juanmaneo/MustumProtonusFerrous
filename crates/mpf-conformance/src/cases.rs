//! Seeded conformance cases, one per ported behavior. Names follow wine's
//! `dlls/<dll>/tests` conventions where applicable.

// The expected values are Wine's literals, copied digit for digit from the `tests/*.c` files;
// truncating them would hide a transcription error.
#![allow(clippy::excessive_precision)]

use crate::Case;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NONCE: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let n = NONCE.fetch_add(1, Ordering::Relaxed);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("mpf-conf-{tag}-{t}-{n}"))
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Wine's `dlls/prntvpt/tests/prntvpt.c` checks invalid provider versions, rejects a zero
/// `PTOpenProviderEx` maximum, and negotiates version 1 for preferred/max versions 1 through 19.
/// A deterministic backend supplies the printer boundary that Wine's native test takes from the
/// host's default printer; no live printer or oracle probe is involved here.
fn prntvpt_provider_version_negotiation() {
    struct DeterministicBackend;

    impl mpf_prntvpt::PrinterBackend for DeterministicBackend {
        fn open_printer(
            &self,
            _printer: &str,
        ) -> Result<mpf_prntvpt::PrinterProfile, mpf_prntvpt::BackendError> {
            Ok(mpf_prntvpt::PrinterProfile::default())
        }
    }

    let backend = DeterministicBackend;

    for version in 0..20 {
        if version == 1 {
            let mut provider = mpf_prntvpt::pt_open_provider(&backend, "printer", version)
                .expect("Wine accepts PTOpenProvider version 1");
            mpf_prntvpt::pt_close_provider(Some(&mut provider))
                .expect("Wine closes a successfully opened provider");
        } else {
            let error = mpf_prntvpt::pt_open_provider(&backend, "printer", version)
                .err()
                .expect("Wine rejects PTOpenProvider versions other than 1");
            assert_eq!(error.hresult(), Some(mpf_prntvpt::E_INVALIDARG));
        }
    }

    for preferred_version in 1..20 {
        let error = mpf_prntvpt::pt_open_provider_ex(&backend, "printer", 0, preferred_version)
            .err()
            .expect("Wine rejects a zero PTOpenProviderEx maximum version");
        assert_eq!(error.hresult(), Some(mpf_prntvpt::E_INVALIDARG));

        for max_version in [1, preferred_version] {
            let (mut provider, negotiated_version) = mpf_prntvpt::pt_open_provider_ex(
                &backend,
                "printer",
                max_version,
                preferred_version,
            )
            .expect("Wine opens a provider for a nonzero maximum version");
            assert_eq!(negotiated_version, 1);
            mpf_prntvpt::pt_close_provider(Some(&mut provider))
                .expect("Wine closes a successfully opened provider");
        }
    }
}

fn shlwapi_path_helpers() {
    let path = w("dir\\file.txt");
    assert_eq!(mpf_shlwapi::path_find_file_name(&path), 4);
    assert_eq!(mpf_shlwapi::path_find_extension(&path), 8);
    assert!(mpf_shlwapi::path_is_relative(&w("file://folder/test.txt")));
    assert!(!mpf_shlwapi::path_is_relative(&w("C:\\test.txt")));

    let unc = w("\\\\server\\share");
    assert!(mpf_shlwapi::path_is_unc(&unc));
    assert!(mpf_shlwapi::path_is_unc_server_share(&unc));
    assert!(mpf_shlwapi::path_is_root(&unc));
    assert_eq!(mpf_shlwapi::path_skip_root(&w("C:\\folder")), Some(3));

    let mut added = w("one\\two");
    assert_eq!(mpf_shlwapi::path_add_backslash(&mut added), Some(8));
    assert_eq!(added, w("one\\two\\"));
    let mut removed = w("C:\\folder\\file.txt");
    assert!(mpf_shlwapi::path_remove_file_spec(&mut removed));
    assert_eq!(removed, w("C:\\folder"));
    let mut stripped = w("short//path\\file.txt");
    mpf_shlwapi::path_strip_path(&mut stripped);
    assert_eq!(stripped, w("file.txt"));

    assert_eq!(mpf_shlwapi::path_get_drive_number(&w("C:\\folder")), 2);
    assert!(mpf_shlwapi::path_is_file_spec(&w("file.txt")));
    assert!(mpf_shlwapi::path_is_lfn_file_spec(&w("long file name.txt")));
    let mut no_extension = w("file.txt");
    mpf_shlwapi::path_remove_extension(&mut no_extension);
    assert_eq!(no_extension, w("file"));
    let mut quoted = w("a path\\file.txt");
    mpf_shlwapi::path_quote_spaces(&mut quoted);
    mpf_shlwapi::path_unquote_spaces(&mut quoted);
    assert_eq!(quoted, w("a path\\file.txt"));

    let is_z_drive = |drive: i32| drive == 25;
    assert!(mpf_shlwapi::path_is_network_path(Some(&unc), is_z_drive));
    assert!(mpf_shlwapi::path_is_network_path(
        Some(&w("Z:\\data")),
        is_z_drive
    ));
    let mut decorated = w("file[1].txt");
    mpf_shlwapi::path_undecorate(&mut decorated);
    assert_eq!(decorated, w("file.txt"));
    let mut slashed = w("C:/dir/sub");
    mpf_shlwapi::fix_slashes_and_colon(&mut slashed);
    assert_eq!(slashed, w("C:\\dir\\sub"));
}

fn shlwapi_string_helpers() {
    let s = w("Testing String");
    assert_eq!(mpf_shlwapi::str_chr(&s, b'S' as u16), Some(8));
    assert_eq!(mpf_shlwapi::str_chr_n(Some(&s), b'r' as u16, 10), None);
    assert_eq!(mpf_shlwapi::str_chr_n(Some(&s), b't' as u16, 10), Some(3));

    let deadbeef = w("DeAdBeEf");
    assert_eq!(mpf_shlwapi::str_str(&deadbeef, &w("AdBe")), Some(2));
    assert_eq!(mpf_shlwapi::str_str(&deadbeef, &w("adbe")), None);
    assert_eq!(mpf_shlwapi::str_str_n(&deadbeef, &w("BeEf"), 4), None);
    assert_eq!(mpf_shlwapi::str_str_n(&deadbeef, &w("BeEf"), 5), Some(4));

    let mut buf = [0u16; 8];
    assert!(mpf_shlwapi::str_cpy(&mut buf, &w("Test")));
    assert!(mpf_shlwapi::str_cat(&mut buf, &w("!")));
    assert_eq!(buf[..6], w("Test!")[..]);
    mpf_shlwapi::str_ncat(&mut buf, &w("XYZ"), 2);
    assert_eq!(buf[..7], w("Test!X")[..]);

    let mut accel = w("&File");
    assert_eq!(mpf_shlwapi::sh_strip_mneumonic(&mut accel), b'F' as u16);
    assert_eq!(accel, w("File"));

    assert_eq!(mpf_shlwapi::str_to_int(&w("-55")), -55);
    assert_eq!(
        mpf_shlwapi::str_to_int64_ex(&w("-0x44fd"), mpf_shlwapi::STIF_SUPPORT_HEX),
        Some(0x44fd)
    );
    assert_eq!(mpf_shlwapi::str_to_int_ex(&w("+ 88987"), 0), None);

    let mut cpy = [0xffffu16; 8];
    assert_eq!(mpf_shlwapi::str_cpy_nx(&mut cpy, Some(&w("hello")), 8), 5);
    assert_eq!(cpy[..6], w("hello")[..]);

    let mut chain = [0x11u16; 33];
    assert_eq!(
        mpf_shlwapi::str_cat_chain(&mut chain, 32, Some(0), Some(&w("DeAd"))),
        4
    );
    assert_eq!(
        mpf_shlwapi::str_cat_chain(&mut chain, 32, None, Some(&w("BeEf"))),
        8
    );
    assert_eq!(chain[..9], w("DeAdBeEf")[..]);

    assert_eq!(mpf_shlwapi::str_spn(Some(&w("abc1")), Some(&w("cba"))), 3);
    assert_eq!(mpf_shlwapi::str_cspn(Some(&w("abc1")), Some(&w("1"))), 3);
    assert_eq!(
        mpf_shlwapi::str_pbrk(Some(&w("hello")), Some(&w("lo"))),
        Some(2)
    );
    assert_eq!(mpf_shlwapi::str_dup(Some(&w("dup"))), w("dup"));
    let mut cat_buf = [0u16; 8];
    assert!(mpf_shlwapi::str_cpy(&mut cat_buf, &w("abc")));
    mpf_shlwapi::str_cat_buff(Some(&mut cat_buf), &w("defgh"), 8);
    assert_eq!(cat_buf[..], w("abcdefg")[..]);
}

fn shlwapi_guid_and_map() {
    assert_eq!(mpf_shlwapi::sh_search_map_int(&[1, 2], &[10, 20], 2), 20);
    assert_eq!(mpf_shlwapi::sh_search_map_int(&[1, 2], &[10, 20], 3), -1);

    let text = w("{01020304-0506-0708-090A-0B0C0D0E0F0A}");
    let guid = mpf_shlwapi::guid_from_string_w(Some(&text)).unwrap();
    let mut buf = [0u16; 39];
    assert_eq!(mpf_shlwapi::sh_string_from_guid(&guid, &mut buf), Some(39));
    assert_eq!(buf[..], text[..]);
    assert_eq!(
        mpf_shlwapi::sh_string_from_guid(&guid, &mut buf[..38]),
        None
    );
}

fn kernelbase_strip_prefix() {
    let mut legacy_backslash = w("C:\\folder");
    assert_eq!(
        mpf_kernelbase::path_add_backslash(&mut legacy_backslash),
        Some(10)
    );
    assert_eq!(legacy_backslash, w("C:\\folder\\"));
    let mut with_backslash = w("C:\\folder");
    assert_eq!(
        mpf_kernelbase::path_cch_add_backslash(&mut with_backslash, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(with_backslash, w("C:\\folder\\"));
    assert_eq!(
        mpf_kernelbase::path_find_file_name(&w("C:\\folder\\file.txt")),
        10
    );
    assert_eq!(
        mpf_kernelbase::path_find_extension(&w("C:\\folder\\file.txt")),
        14
    );
    assert_eq!(
        mpf_kernelbase::path_cch_find_extension(&w("C:\\folder\\file.txt"), 64),
        (mpf_kernelbase::S_OK, Some(14))
    );
    let mut legacy_extension = w("C:\\folder\\file");
    assert!(mpf_kernelbase::path_add_extension(
        &mut legacy_extension,
        &w(".txt")
    ));
    assert_eq!(legacy_extension, w("C:\\folder\\file.txt"));
    mpf_kernelbase::path_remove_extension(&mut legacy_extension);
    assert_eq!(legacy_extension, w("C:\\folder\\file"));
    let mut quoted_path = w("\"C:\\folder\\file.txt\"");
    mpf_kernelbase::path_unquote_spaces(&mut quoted_path);
    assert_eq!(quoted_path, w("C:\\folder\\file.txt"));
    let mut legacy_renamed = w("C:\\folder\\file.old");
    assert!(mpf_kernelbase::path_rename_extension(
        &mut legacy_renamed,
        &w(".new")
    ));
    assert_eq!(legacy_renamed, w("C:\\folder\\file.new"));
    let mut extension = w("C:\\folder\\file.txt");
    assert_eq!(
        mpf_kernelbase::path_cch_remove_extension(&mut extension, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(extension, w("C:\\folder\\file"));
    let mut renamed = w("C:\\folder\\file.old");
    assert_eq!(
        mpf_kernelbase::path_cch_rename_extension(&mut renamed, 64, &w("new")),
        mpf_kernelbase::S_OK
    );
    assert_eq!(renamed, w("C:\\folder\\file.new"));
    let mut with_extension = w("C:\\folder\\file.old");
    assert_eq!(
        mpf_kernelbase::path_cch_add_extension(&mut with_extension, 64, &w(".new")),
        mpf_kernelbase::S_FALSE
    );
    assert_eq!(with_extension, w("C:\\folder\\file.old"));
    assert!(mpf_kernelbase::path_cch_is_root(&w("C:\\")));
    assert!(mpf_kernelbase::path_is_root(&w("C:\\")));
    assert!(!mpf_kernelbase::path_cch_is_root(&w("C:\\folder")));
    assert!(mpf_kernelbase::path_cch_is_root(&w("\\\\server\\share")));
    assert_eq!(
        mpf_kernelbase::path_is_unc_ex(&w("\\\\server\\share")),
        (true, Some(2))
    );
    assert_eq!(
        mpf_kernelbase::path_is_unc_ex(&w("\\\\?\\UNC\\server")),
        (true, Some(8))
    );
    assert_eq!(
        mpf_kernelbase::path_is_unc_ex(&w("C:\\path")),
        (false, None)
    );
    assert!(mpf_kernelbase::path_is_relative(&w("file.txt")));
    assert!(!mpf_kernelbase::path_is_file_spec(&w("C:\\file.txt")));
    assert!(mpf_kernelbase::path_is_file_spec(&w("file.txt")));
    assert_eq!(mpf_kernelbase::path_get_drive_number(&w("C:\\file.txt")), 2);
    assert_eq!(
        mpf_kernelbase::path_get_drive_number(&w("\\\\?\\C:\\file.txt")),
        2
    );
    assert_eq!(
        mpf_kernelbase::path_common_prefix(&w("C:\\one\\a"), &w("c:\\one\\b")),
        6
    );
    assert!(mpf_kernelbase::path_is_prefix(&w("C:\\"), &w("C:\\folder")));
    assert!(mpf_kernelbase::path_is_same_root(
        &w("C:\\one"),
        &w("C:\\two")
    ));
    assert!(mpf_kernelbase::path_is_url(Some(&w(
        "https://example.test/path"
    ))));
    assert!(!mpf_kernelbase::path_is_url(Some(&w("not a url"))));
    assert_eq!(
        mpf_kernelbase::path_canonicalize(Some(&w("C:\\one\\.\\..\\two\\three\\.."))),
        Some(w("C:\\two"))
    );
    assert_eq!(
        mpf_kernelbase::path_canonicalize(Some(&w(""))),
        Some(w("\\"))
    );
    assert_eq!(mpf_kernelbase::path_canonicalize(None), None);
    assert_eq!(
        mpf_kernelbase::path_combine(Some(&w("C:\\a")), Some(&w("..\\b"))),
        Some(w("C:\\b"))
    );
    let mut appended = w("C:\\a");
    assert!(mpf_kernelbase::path_append(
        Some(&mut appended),
        Some(&w("\\b"))
    ));
    assert_eq!(appended, w("C:\\a\\b"));
    assert!(!mpf_kernelbase::path_is_relative(&w("C:\\file.txt")));
    assert!(!mpf_kernelbase::path_is_relative(&w("\\rooted")));
    assert!(mpf_kernelbase::path_is_unc(&w("\\\\server\\share")));
    assert!(mpf_kernelbase::path_is_unc_server(&w("\\\\server")));
    assert!(!mpf_kernelbase::path_is_unc_server(&w("\\\\server\\share")));
    assert!(mpf_kernelbase::path_is_unc_server_share(&w(
        "\\\\server\\share"
    )));
    assert!(!mpf_kernelbase::path_is_unc_server_share(&w(
        "\\\\server\\share\\file"
    )));
    let mut legacy_path = w("C:\\folder\\file.txt");
    assert!(mpf_kernelbase::path_remove_file_spec(&mut legacy_path));
    assert_eq!(legacy_path, w("C:\\folder"));
    let mut legacy_trailing = w("C:\\folder\\");
    assert_eq!(
        mpf_kernelbase::path_remove_backslash(&mut legacy_trailing),
        9
    );
    assert_eq!(legacy_trailing, w("C:\\folder"));
    let mut trailing = w("C:\\folder\\");
    assert_eq!(
        mpf_kernelbase::path_cch_remove_backslash(&mut trailing, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(trailing, w("C:\\folder"));
    let mut trailing_ex = w("C:\\folder\\");
    assert_eq!(
        mpf_kernelbase::path_cch_remove_backslash_ex(&mut trailing_ex, 64),
        (mpf_kernelbase::S_OK, Some(9), 55)
    );
    assert_eq!(trailing_ex, w("C:\\folder"));
    let mut root = w("C:\\folder\\file");
    assert_eq!(
        mpf_kernelbase::path_cch_strip_to_root(&mut root, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(root, w("C:\\"));
    assert_eq!(
        mpf_kernelbase::path_get_char_type(b'\\' as u16),
        mpf_kernelbase::GCT_SEPARATOR
    );
    assert_eq!(
        mpf_kernelbase::path_get_char_type(b'?' as u16),
        mpf_kernelbase::GCT_WILD
    );
    assert_eq!(
        mpf_kernelbase::path_get_char_type(b'A' as u16),
        mpf_kernelbase::GCT_SHORTCHAR | mpf_kernelbase::GCT_LFNCHAR
    );
    let mut quoted_path = w("C:\\Program Files\\app.exe");
    mpf_kernelbase::path_quote_spaces(&mut quoted_path);
    assert_eq!(quoted_path, w("\"C:\\Program Files\\app.exe\""));
    let mut icon_path = w("\" C:\\Program Files\\app.exe \",5");
    assert_eq!(mpf_kernelbase::path_parse_icon_location(&mut icon_path), 5);
    assert_eq!(icon_path, w("C:\\Program Files\\app.exe"));
    assert!(mpf_kernelbase::path_is_lfn_file_spec(Some(&w(
        "program-file.exe"
    ))));
    assert!(!mpf_kernelbase::path_is_lfn_file_spec(Some(&w("PROG.EXE"))));
    assert!(mpf_kernelbase::path_is_valid_char(
        b'?' as u16,
        mpf_kernelbase::PATH_CHAR_CLASS_LETTER
    ));
    assert!(!mpf_kernelbase::path_is_valid_char(
        b'?' as u16,
        mpf_kernelbase::PATH_CHAR_CLASS_OTHER_VALID
    ));
    assert_eq!(
        mpf_kernelbase::path_find_next_component(&w("C:\\folder\\file.txt")),
        Some(3)
    );
    assert_eq!(
        mpf_kernelbase::path_get_args(&w("\"C:\\Program Files\\app.exe\" --help")),
        27
    );
    assert_eq!(mpf_kernelbase::path_skip_root(&w("C:\\folder")), Some(3));
    assert_eq!(
        mpf_kernelbase::path_skip_root(&w("\\\\server\\share\\file")),
        Some(15)
    );
    let mut stripped_path = w("C:\\folder\\file.txt");
    mpf_kernelbase::path_strip_path(&mut stripped_path);
    assert_eq!(stripped_path, w("file.txt"));
    let mut legacy_root = w("C:\\folder\\file");
    assert!(mpf_kernelbase::path_strip_to_root(&mut legacy_root));
    assert_eq!(legacy_root, w("C:\\"));
    let mut legacy_blanks = w("  C:\\folder\\file  ");
    mpf_kernelbase::path_remove_blanks(&mut legacy_blanks);
    assert_eq!(legacy_blanks, w("C:\\folder\\file"));
    let mut file_spec = w("C:\\folder\\file.txt");
    assert_eq!(
        mpf_kernelbase::path_cch_remove_file_spec(&mut file_spec, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(file_spec, w("C:\\folder"));
    assert_eq!(
        mpf_kernelbase::path_cch_skip_root(&w("C:\\folder")),
        (mpf_kernelbase::S_OK, 3)
    );
    assert_eq!(
        mpf_kernelbase::path_cch_skip_root(&w("\\\\server\\share\\file")),
        (mpf_kernelbase::S_OK, 15)
    );

    let mut drive = w("\\\\?\\C:\\folder");
    assert_eq!(
        mpf_kernelbase::path_cch_strip_prefix(&mut drive, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(drive, w("C:\\folder"));

    let mut unc = w("\\\\?\\UNC\\server\\share");
    assert_eq!(
        mpf_kernelbase::path_cch_strip_prefix(&mut unc, 64),
        mpf_kernelbase::S_OK
    );
    assert_eq!(unc, w("\\\\server\\share"));
}

fn msvcrt_wide_compare() {
    // mirrors dlls/msvcrt/tests/string.c test_wcscmp: sign-only expectations
    assert_eq!(mpf_msvcrt::wcscmp(&w("a"), &w("z")).signum(), -1);
    assert_eq!(mpf_msvcrt::wcscmp(&w("z"), &w("a")).signum(), 1);
    assert_eq!(mpf_msvcrt::wcscmp(&w("f"), &w("f")), 0);
    assert_eq!(mpf_msvcrt::wcslen(&w("hello")), 5);
    assert_eq!(mpf_msvcrt::wcsicmp(&w("HeLLo"), &w("hello")), 0);
}

fn oleaut32_narrowing() {
    // mirrors dlls/oleaut32/tests/vartype.c CONVERTRANGE/OVERFLOWRANGE bounds
    assert_eq!(mpf_oleaut32::var_i1_from_i2(-128), Ok(-128));
    assert_eq!(
        mpf_oleaut32::var_i1_from_i2(128),
        Err(mpf_oleaut32::DISP_E_OVERFLOW)
    );
    assert_eq!(mpf_oleaut32::var_i1_from_ui1(127), Ok(127));
    assert_eq!(
        mpf_oleaut32::var_i1_from_ui1(128),
        Err(mpf_oleaut32::DISP_E_OVERFLOW)
    );
    assert_eq!(
        mpf_oleaut32::var_ui1_from_i1(-1),
        Err(mpf_oleaut32::DISP_E_OVERFLOW)
    );
    assert_eq!(mpf_oleaut32::var_ui1_from_i2(255), Ok(255));
    assert_eq!(
        mpf_oleaut32::var_ui1_from_i2(256),
        Err(mpf_oleaut32::DISP_E_OVERFLOW)
    );
}

fn rpcrt4_uuid_string_roundtrip() {
    // mirrors dlls/rpcrt4/tests/rpc.c test_UuidFromString
    let text = "00112233-4455-6677-8899-aabbccddeeff";
    let uuid = mpf_rpcrt4::from_string(Some(text)).unwrap();
    assert_eq!(mpf_rpcrt4::to_string(Some(&uuid)), text);
    assert_eq!(
        mpf_rpcrt4::from_string(Some("g0112233-4455-6677-8899-aabbccddeeff")),
        Err(mpf_rpcrt4::UuidError)
    );
    assert_eq!(
        mpf_rpcrt4::from_string(None),
        Ok(mpf_rpcrt4::Uuid::default())
    );
}

fn rpc_uuid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> mpf_rpcrt4::Uuid {
    mpf_rpcrt4::Uuid {
        data1,
        data2,
        data3,
        data4,
    }
}

fn rpcrt4_uuid_equal_grid() {
    // mirrors dlls/rpcrt4/tests/rpc.c test_UuidEqual (Uuid_Table / Uuid_Comparison_Grid)
    let table = [
        rpc_uuid(0x0000_0000, 0x0000, 0x0000, [0x00; 8]),
        rpc_uuid(
            0xdead_beef,
            0xdead,
            0xbeef,
            [0x10, 0x21, 0x35, 0x56, 0x89, 0xa0, 0xf4, 0x8a],
        ),
        rpc_uuid(
            0xabad_feed,
            0x49ff,
            0xbead,
            [0x8a, 0xf4, 0xa0, 0x89, 0x56, 0x35, 0x21, 0x10],
        ),
        rpc_uuid(
            0x93da_375c,
            0x1324,
            0x1355,
            [0x87, 0xff, 0x49, 0x44, 0x34, 0x44, 0x22, 0x19],
        ),
        rpc_uuid(
            0xdead_beef,
            0xdead,
            0xbeef,
            [0x10, 0x21, 0x35, 0x56, 0x89, 0xa0, 0xf4, 0x8b],
        ),
        rpc_uuid(
            0x9bad_feed,
            0x49ff,
            0xbead,
            [0x8a, 0xf4, 0xa0, 0x89, 0x56, 0x35, 0x21, 0x10],
        ),
        rpc_uuid(0x0000_0000, 0x0001, 0x0000, [0x00; 8]),
        rpc_uuid(0x0000_0000, 0x0000, 0x0000, [0, 0, 0, 0, 0, 0, 0, 1]),
        rpc_uuid(
            0x1231_2312,
            0x1231,
            0x1231,
            [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xff],
        ),
        rpc_uuid(0x1111_1111, 0x1111, 0x1111, [0x11; 8]),
    ];
    // index 10 is NULL, which `table.get` yields as None
    #[rustfmt::skip]
    let grid: [[bool; 11]; 11] = [
        [true,  false, false, false, false, false, false, false, false, false, true ],
        [false, true,  false, false, false, false, false, false, false, false, false],
        [false, false, true,  false, false, false, false, false, false, false, false],
        [false, false, false, true,  false, false, false, false, false, false, false],
        [false, false, false, false, true,  false, false, false, false, false, false],
        [false, false, false, false, false, true,  false, false, false, false, false],
        [false, false, false, false, false, false, true,  false, false, false, false],
        [false, false, false, false, false, false, false, true,  false, false, false],
        [false, false, false, false, false, false, false, false, true,  false, false],
        [false, false, false, false, false, false, false, false, false, true,  false],
        [true,  false, false, false, false, false, false, false, false, false, true ],
    ];
    for (i1, row) in grid.iter().enumerate() {
        for (i2, expected) in row.iter().enumerate() {
            assert_eq!(
                mpf_rpcrt4::uuid_equal(table.get(i1), table.get(i2)),
                *expected,
                "UuidEqual({i1}, {i2})"
            );
        }
    }
}

fn ole32_thread_com_state() {
    // mirrors dlls/ole32/compobj.c CoGetState/CoSetState semantics
    mpf_ole32::co_set_state(None);
    assert!(mpf_ole32::co_get_state().is_none());
    mpf_ole32::co_set_state(Some(std::rc::Rc::new(String::from("apartment state"))));
    assert_eq!(
        mpf_ole32::co_get_state()
            .unwrap()
            .downcast_ref::<String>()
            .unwrap(),
        "apartment state"
    );
    mpf_ole32::co_set_state(None);
    assert!(mpf_ole32::is_equal_guid(None, Some(&[0; 16])));
}

fn ole32_guid_strings() {
    // mirrors dlls/combase/combase.c CLSIDFromString, IIDFromString and StringFromGUID2
    let text = w("{01020304-0506-0708-090A-0B0C0D0E0F0A}");
    let clsid = mpf_ole32::clsid_from_string(Some(&text)).unwrap();
    assert_eq!(mpf_ole32::clsid_from_string(None), Some(Default::default()));
    assert_eq!(mpf_ole32::iid_from_string(Some(&text)), Ok(clsid));
    assert_eq!(
        mpf_ole32::iid_from_string(Some(&w("{01020304-0506}"))),
        Err(mpf_ole32::IidStringError::InvalidArg)
    );
    let mut buf = [0u16; 39];
    assert_eq!(mpf_ole32::string_from_guid2(Some(&clsid), &mut buf), 39);
    assert_eq!(buf[..], text[..]);
}

fn shell32_pidl_layout() {
    // mirrors dlls/shell32/pidl.c ILGetSize/ILGetNext/ILFindLastID
    let pidl = [3, 0, 0xaa, 4, 0, 0xbb, 0xcc, 0, 0];
    assert_eq!(mpf_shell32::il_get_size(&pidl), Some(9));
    assert_eq!(
        mpf_shell32::il_combine(Some(&[3, 0, 0xaa, 0, 0]), Some(&[4, 0, 0xbb, 0xcc, 0, 0])),
        Some(pidl.to_vec())
    );
    assert_eq!(mpf_shell32::il_clone(&pidl), Some(pidl.to_vec()));
    assert_eq!(
        mpf_shell32::il_clone_first(&pidl),
        Some(vec![3, 0, 0xaa, 0, 0])
    );
    assert_eq!(mpf_shell32::il_get_next(&pidl, 0), Some(3));
    assert_eq!(mpf_shell32::il_find_last_id(&pidl), Some(3));
    assert_eq!(mpf_shell32::il_get_size(&[0, 0]), Some(2));
    let mut removable = pidl;
    assert!(mpf_shell32::il_remove_last_id(&mut removable));
    assert_eq!(mpf_shell32::il_get_size(&removable), Some(5));
}

fn ucrtbase_ctype_predicates() {
    // mirrors dlls/msvcrt/ctype.c __isascii/__toascii/__iscsym/__iscsymf
    assert!(mpf_ucrtbase::is_ascii(0x7f));
    assert!(!mpf_ucrtbase::is_ascii(0x80));
    assert_eq!(mpf_ucrtbase::to_ascii(0xc1), 0x41);
    assert!(mpf_ucrtbase::is_csym(i32::from(b'_')));
    assert!(!mpf_ucrtbase::is_csym(-1));
    assert!(mpf_ucrtbase::is_csymf(i32::from(b'z')));
    assert!(!mpf_ucrtbase::is_csymf(i32::from(b'9')));
}

fn ucrtbase_onexit_table() {
    // mirrors dlls/ucrtbase/tests/misc.c on-exit table expectations
    let mut table = mpf_ucrtbase::OnExitTable::new();
    assert_eq!(mpf_ucrtbase::initialize_onexit_table(None), -1);
    assert_eq!(mpf_ucrtbase::register_onexit_function(None, None), -1);
    assert_eq!(
        mpf_ucrtbase::register_onexit_function(Some(&mut table), None),
        0
    );
    assert_eq!(mpf_ucrtbase::execute_onexit_table(Some(&mut table)), 0);
    assert!(table.is_empty());
}

fn kernel32_lstrlen_semantics() {
    // mirrors dlls/kernel32/tests/string.c lstrlenW expectations
    assert_eq!(
        mpf_kernel32::lstrlen_w(&w("hello")),
        5,
        "lstrlen_w miscounts"
    );
}

fn kernel32_lstrcpyn_truncation() {
    let src = w("abcdef");
    let mut dst = [0u16; 4];
    let n = mpf_kernel32::lstrcpyn_w(&mut dst, &src);
    assert_eq!(n, 6, "lstrcpyn_w returns the source length");
    assert_eq!(
        dst,
        [b'a' as u16, b'b' as u16, b'c' as u16, 0],
        "lstrcpyn_w truncates and terminates"
    );
}

fn ntdll_rtl_compare() {
    use mpf_ntdll::unicode::*;
    let a = WideString::from_utf8("abc");
    let b = WideString::from_utf8("abd");
    assert!(rtl_compare_unicode_strings(&a, &b) < 0, "compare wrong");
    assert!(
        rtl_compare_unicode_strings(&a, &WideString::from_utf8("ABD")) > 0,
        "compare ordering wrong"
    );
    assert!(
        rtl_equal_unicode_string_ignore_case(&a, &WideString::from_utf8("ABC")),
        "ignore-case equal wrong"
    );
    assert!(
        !rtl_equal_unicode_string(&a, &WideString::from_utf8("ABC")),
        "exact equal wrong"
    );
}

fn ntdll_ansi_roundtrip() {
    use mpf_ntdll::unicode::*;
    let wide = WideString::from_utf8("abc");
    let ansi = rtl_unicode_string_to_ansi_string(&wide);
    assert_eq!(ansi, b"abc", "unicode -> ansi wrong");
    assert_eq!(
        rtl_ansi_string_to_unicode_string(&ansi),
        wide,
        "ansi -> unicode wrong"
    );
}

fn ntdll_heap() {
    use mpf_ntdll::heap::*;
    let heap = rtl_process_heap();
    let p = rtl_allocate_heap(heap, 128, true);
    assert!(!p.is_null(), "alloc failed");
    let bytes = unsafe { std::slice::from_raw_parts(p, 128) };
    assert!(bytes.iter().all(|&b| b == 0), "not zeroed");
    assert_eq!(rtl_free_heap(heap, p), 1_u8, "free failed");
}

fn ntdll_critical_section() {
    use mpf_ntdll::critical_section::CriticalSection;
    let cs = CriticalSection::new();
    let _g1 = cs.enter();
    let _g2 = cs.enter();
    // same thread: recursive try must succeed
    assert!(cs.try_enter().is_some(), "recursive try_enter failed");
}

fn ntdll_object_handles() {
    use mpf_ntdll::ntstatus::{is_success, STATUS_INVALID_HANDLE};
    use mpf_ntdll::object::ObjectManager;
    let mut om = ObjectManager::new();
    let h = om.allocate_handle(3);
    assert_eq!(om.query_object(h), Some(3), "handle query wrong");
    assert!(is_success(om.close_handle(h)), "handle close wrong");
    assert_eq!(
        om.close_handle(h),
        STATUS_INVALID_HANDLE,
        "double close wrong"
    );
}

// These are source-seeded, host-only Runtime consumers, not live Wine or NT ABI probes.
// Sources below are pinned to https://github.com/wine-mirror/wine/tree/wine-11.22.

/// Seeds: `dlls/ntdll/tests/sync.c::test_event` and `server/event.c`'s
/// `event_op`, `query_event`, `event_sync_satisfied`; `server/handle.c`'s
/// `duplicate_handle`, `close_handle`, `get_handle_obj` preserve identity and check rights.
fn ntdll_runtime_event_duplicates_and_rights() {
    use mpf_ntdll::runtime::{AccessMask, Runtime, RuntimeError, WaitResult, WaitTimeout};
    use mpf_ntdll::sync::{EventBasicInformation, EventKind, WaitOutcome};
    use std::time::Duration;

    let runtime = Runtime::new();
    let poll = WaitTimeout::Finite(Duration::ZERO);
    let satisfied = WaitResult::Satisfied(WaitOutcome::Signaled(0));
    for kind in [EventKind::Notification, EventKind::Synchronization] {
        let original = runtime
            .create_event(kind, false, AccessMask::ALL)
            .expect("create an initially clear event with all supported rights");
        let observer = runtime
            .duplicate(&original, AccessMask::QUERY_STATE)
            .expect("duplicate query rights without copying event state");
        let modifier = runtime
            .duplicate(&original, AccessMask::MODIFY_STATE)
            .expect("duplicate event modify rights");
        let waiter = runtime
            .duplicate(&original, AccessMask::SYNCHRONIZE)
            .expect("duplicate event wait rights");
        assert_ne!(
            original.value(),
            observer.value(),
            "duplicates are new entries"
        );
        assert_eq!(
            runtime.set_event(&observer),
            Err(RuntimeError::AccessDenied),
            "query rights must not permit signaling"
        );
        assert_eq!(
            runtime.reset_event(&observer),
            Err(RuntimeError::AccessDenied),
            "query rights must not permit resetting"
        );
        assert_eq!(
            runtime.query_event(&modifier),
            Err(RuntimeError::AccessDenied),
            "modify rights must not permit querying"
        );
        assert_eq!(
            runtime.wait(&observer, poll),
            Err(RuntimeError::AccessDenied),
            "query rights must not permit waiting"
        );
        // Runtime has no token/DACL machinery to authorize Wine's possible rights escalation.
        assert_eq!(
            runtime
                .duplicate(&observer, AccessMask::ALL)
                .expect_err("Runtime rejects rights escalation"),
            RuntimeError::AccessDenied,
            "a reduced-rights runtime duplicate cannot regain rights"
        );
        runtime
            .close(&original)
            .expect("close only the source entry");
        assert_eq!(
            runtime.query_event(&original),
            Err(RuntimeError::InvalidHandle),
            "closing the original invalidates its token"
        );
        assert_eq!(
            runtime.set_event(&modifier),
            Ok(false),
            "duplicates retain the clear event"
        );
        assert_eq!(
            runtime.set_event(&modifier),
            Ok(true),
            "setting twice reports the shared old state"
        );
        assert_eq!(
            runtime.query_event(&observer),
            Ok(EventBasicInformation {
                event_type: kind,
                event_state: true
            }),
            "query sees the state set through another handle after source closure"
        );
        assert_eq!(
            runtime.wait(&waiter, poll),
            Ok(satisfied),
            "the duplicate acquires the signaled event"
        );
        let manual_reset = kind == EventKind::Notification;
        assert_eq!(
            runtime
                .query_event(&observer)
                .expect("query after acquiring the event")
                .event_state,
            manual_reset,
            "only auto-reset events are consumed by a successful wait"
        );
        let repeated_wait = if manual_reset {
            satisfied
        } else {
            WaitResult::TimedOut
        };
        assert_eq!(
            runtime.wait(&waiter, poll),
            Ok(repeated_wait),
            "manual-reset signals persist; auto-reset signals do not"
        );
        assert_eq!(
            runtime.reset_event(&modifier),
            Ok(manual_reset),
            "reset reports the remaining shared state"
        );
        assert_eq!(
            runtime.reset_event(&modifier),
            Ok(false),
            "resetting an already clear event reports false"
        );
        assert_eq!(
            runtime.wait(&waiter, poll),
            Ok(WaitResult::TimedOut),
            "a reset event is no longer ready"
        );
        for entry in [&observer, &modifier, &waiter] {
            runtime
                .close(entry)
                .expect("close each surviving duplicate regardless of its rights");
        }
        assert_eq!(
            runtime.close(&original),
            Err(RuntimeError::InvalidHandle),
            "double close is invalid"
        );
    }
}

/// Seed: `wine-11.22/dlls/ntdll/tests/sync.c::test_semaphore` checks the
/// 1/2 counts, acquisition, invalid releases, previous counts and overflow;
/// `server/semaphore.c::semaphore_sync_satisfied` consumes exactly one unit.
fn ntdll_runtime_semaphore_acquire_release() {
    use mpf_ntdll::runtime::{AccessMask, Runtime, RuntimeError, WaitResult, WaitTimeout};
    use mpf_ntdll::sync::{SemaphoreBasicInformation, SyncError, WaitOutcome};
    use std::time::Duration;

    let runtime = Runtime::new();
    let poll = WaitTimeout::Finite(Duration::ZERO);
    let satisfied = WaitResult::Satisfied(WaitOutcome::Signaled(0));
    assert_eq!(
        runtime
            .create_semaphore(2, 1, AccessMask::ALL)
            .expect_err("initial count cannot exceed the maximum"),
        RuntimeError::Sync(SyncError::InvalidParameter),
        "Wine rejects an initial count above the maximum"
    );
    let semaphore = runtime
        .create_semaphore(1, 2, AccessMask::ALL)
        .expect("create the 1/2 semaphore");
    assert_eq!(
        runtime.query_semaphore(&semaphore),
        Ok(SemaphoreBasicInformation {
            current_count: 1,
            maximum_count: 2
        }),
        "creation preserves both counts"
    );
    assert_eq!(
        runtime.wait(&semaphore, poll),
        Ok(satisfied),
        "acquire the initial unit"
    );
    assert_eq!(
        runtime.wait(&semaphore, poll),
        Ok(WaitResult::TimedOut),
        "an empty semaphore times out"
    );
    for invalid_count in [-1, 0] {
        assert_eq!(
            runtime.release_semaphore(&semaphore, invalid_count),
            Err(RuntimeError::Sync(SyncError::InvalidParameter)),
            "release must be positive"
        );
    }
    assert_eq!(
        runtime.release_semaphore(&semaphore, 3),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded)),
        "release cannot exceed the maximum"
    );
    assert_eq!(
        runtime.query_semaphore(&semaphore),
        Ok(SemaphoreBasicInformation {
            current_count: 0,
            maximum_count: 2
        }),
        "failed waits and releases leave an empty semaphore unchanged"
    );
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Ok(0),
        "first release reports zero previous units"
    );
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Ok(1),
        "second release reports one previous unit"
    );
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded)),
        "a full semaphore rejects another unit"
    );
    assert_eq!(
        runtime.query_semaphore(&semaphore),
        Ok(SemaphoreBasicInformation {
            current_count: 2,
            maximum_count: 2
        }),
        "overflow leaves the full count unchanged"
    );
    for _acquisition in 0..2 {
        assert_eq!(
            runtime.wait(&semaphore, poll),
            Ok(satisfied),
            "each released unit permits one acquisition"
        );
    }
    assert_eq!(
        runtime.wait(&semaphore, poll),
        Ok(WaitResult::TimedOut),
        "two releases permit exactly two acquisitions"
    );
    runtime.close(&semaphore).expect("close the semaphore");
}

/// Seeds: `wine-11.22/server/thread.c::wait_on_handles` validates the entire
/// set first; `check_wait`/`end_wait` select in order or consume all atomically.
/// Uses distinct objects for wait-any, independent of concurrent alias support work.
fn ntdll_runtime_atomic_multiwait() {
    use mpf_ntdll::runtime::{
        AccessMask, Runtime, RuntimeError, WaitMode, WaitResult, WaitTimeout,
    };
    use mpf_ntdll::sync::{EventKind, WaitOutcome};
    use std::time::Duration;

    let runtime = Runtime::new();
    let poll = WaitTimeout::Finite(Duration::ZERO);
    let satisfied = WaitResult::Satisfied(WaitOutcome::Signaled(0));
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create a ready auto-reset event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create an empty semaphore");
    assert_eq!(
        runtime.wait_multiple(
            &[&event, &semaphore],
            WaitMode::All,
            WaitTimeout::Finite(Duration::from_millis(5))
        ),
        Ok(WaitResult::TimedOut),
        "wait-all must time out without partially acquiring the ready event"
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query after wait-all timeout")
            .event_state,
        "timed-out wait-all leaves the auto-reset event signaled"
    );
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Ok(0),
        "make both objects ready"
    );
    let restricted = runtime
        .duplicate(&semaphore, AccessMask::QUERY_STATE)
        .expect("create a handle without synchronize rights");
    let closed = runtime
        .duplicate(&semaphore, AccessMask::SYNCHRONIZE)
        .expect("create a handle to close before waiting");
    runtime
        .close(&closed)
        .expect("invalidate the later wait-set entry");
    for mode in [WaitMode::Any, WaitMode::All] {
        assert_eq!(
            runtime.wait_multiple(&[&event, &restricted], mode, poll),
            Err(RuntimeError::AccessDenied),
            "even a ready first entry cannot bypass later access checks"
        );
        assert_eq!(
            runtime.wait_multiple(&[&event, &closed], mode, poll),
            Err(RuntimeError::InvalidHandle),
            "even a ready first entry cannot bypass later handle checks"
        );
    }
    let alias = runtime
        .duplicate(&event, AccessMask::SYNCHRONIZE)
        .expect("duplicate the ready event for wait-all validation");
    assert_eq!(
        runtime.wait_multiple(&[&event, &alias], WaitMode::All, poll),
        Err(RuntimeError::DuplicateObject),
        "wait-all rejects aliases of the same object without consumption"
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query after rejected waits")
            .event_state,
        "rejected waits cannot consume the event"
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query after rejected waits")
            .current_count,
        1,
        "rejected waits cannot consume a semaphore unit"
    );
    assert_eq!(
        runtime.wait_multiple(&[&event, &semaphore], WaitMode::All, poll),
        Ok(satisfied),
        "a ready wait-all consumes both objects and reports index zero"
    );
    assert!(
        !runtime
            .query_event(&event)
            .expect("query after successful wait-all")
            .event_state,
        "successful wait-all consumes the auto-reset signal"
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query after successful wait-all")
            .current_count,
        0,
        "successful wait-all consumes a semaphore unit"
    );
    assert_eq!(
        runtime.set_event(&event),
        Ok(false),
        "restore the event for wait-any"
    );
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Ok(0),
        "restore the semaphore for wait-any"
    );
    assert_eq!(
        runtime.wait_multiple(&[&event, &semaphore], WaitMode::Any, poll),
        Ok(satisfied),
        "wait-any chooses the first ready entry"
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query the unselected semaphore")
            .current_count,
        1,
        "wait-any consumes only the selected object"
    );
    assert_eq!(
        runtime.wait_multiple(&[&event, &semaphore], WaitMode::Any, poll),
        Ok(WaitResult::Satisfied(WaitOutcome::Signaled(1))),
        "wait-any reports the second entry after the first is consumed"
    );
    assert_eq!(
        runtime.wait_multiple(&[&event, &semaphore], WaitMode::Any, poll),
        Ok(WaitResult::TimedOut),
        "both objects are now consumed"
    );
    for entry in [&event, &semaphore, &restricted, &alias] {
        runtime
            .close(entry)
            .expect("close all remaining multiwait handles");
    }
}

/// Seeds: `wine-11.22/server/event.c::event_sync_signal`,
/// `server/semaphore.c::release_semaphore`, `server/thread.c::wake_up`.
/// Host channels coordinate the consumer; only Runtime signals satisfy its waits.
fn ntdll_runtime_cross_thread_wake() {
    use mpf_ntdll::runtime::{AccessMask, Runtime, WaitResult, WaitTimeout};
    use mpf_ntdll::sync::{EventKind, WaitOutcome};
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Duration;

    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create the cross-thread event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create the cross-thread semaphore");
    let event_waiter = runtime
        .duplicate(&event, AccessMask::SYNCHRONIZE)
        .expect("give the consumer event wait rights only");
    let semaphore_waiter = runtime
        .duplicate(&semaphore, AccessMask::SYNCHRONIZE)
        .expect("give the consumer semaphore wait rights only");
    let waiting_runtime = runtime.clone();
    let bound = Duration::from_secs(2);
    let timeout = WaitTimeout::Finite(bound);
    let (ready_sender, ready_receiver) = channel();
    let (done_sender, done_receiver) = channel();
    std::thread::scope(|scope| {
        let event_token = &event_waiter;
        let semaphore_token = &semaphore_waiter;
        let consumer = scope.spawn(move || {
            ready_sender
                .send(())
                .expect("announce the consumer before its finite wait");
            let event_result = waiting_runtime.wait(event_token, timeout);
            done_sender
                .send(event_result)
                .expect("report event completion to the harness");
            let semaphore_result = waiting_runtime.wait(semaphore_token, timeout);
            done_sender
                .send(semaphore_result)
                .expect("report semaphore completion to the harness");
        });
        let ready = ready_receiver.recv_timeout(bound);
        // A readiness message cannot prove internal queue registration; do not rely on sleeps.
        let before_event = done_receiver.recv_timeout(Duration::from_millis(20));
        let signaled = runtime.set_event(&event);
        let event_completion = done_receiver.recv_timeout(bound);
        let before_semaphore = done_receiver.recv_timeout(Duration::from_millis(20));
        let released = runtime.release_semaphore(&semaphore, 1);
        let semaphore_completion = done_receiver.recv_timeout(bound);
        // Join before asserting parent-side results, including all failure paths.
        consumer
            .join()
            .expect("the finite-wait consumer exits without panicking");
        ready.expect("the consumer announces readiness within the bound");
        assert_eq!(
            before_event,
            Err(RecvTimeoutError::Timeout),
            "the clear event cannot complete before signaling"
        );
        assert_eq!(
            signaled,
            Ok(false),
            "signal the shared event from the producer thread"
        );
        assert_eq!(
            event_completion,
            Ok(Ok(WaitResult::Satisfied(WaitOutcome::Signaled(0)))),
            "the cloned runtime wakes on the producer's event signal"
        );
        assert_eq!(
            before_semaphore,
            Err(RecvTimeoutError::Timeout),
            "the empty semaphore cannot complete before release"
        );
        assert_eq!(
            released,
            Ok(0),
            "release the shared semaphore from the producer thread"
        );
        assert_eq!(
            semaphore_completion,
            Ok(Ok(WaitResult::Satisfied(WaitOutcome::Signaled(0)))),
            "the cloned runtime wakes on the producer's semaphore release"
        );
    });
    assert!(
        !runtime
            .query_event(&event)
            .expect("query the consumed cross-thread event")
            .event_state,
        "the consumer auto-resets the shared event"
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query the acquired cross-thread semaphore")
            .current_count,
        0,
        "the consumer acquires exactly the released unit"
    );
    for entry in [&event, &semaphore, &event_waiter, &semaphore_waiter] {
        runtime
            .close(entry)
            .expect("close cross-thread handles after joining the consumer");
    }
}

fn ntdll_exception_guard() {
    use mpf_ntdll::exception::{guard, EXCEPTION_RUST_PANIC};
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = guard(|| -> u32 { panic!("boom") });
    std::panic::set_hook(prev);
    assert_eq!(
        r.unwrap_err().code,
        EXCEPTION_RUST_PANIC,
        "panic not converted"
    );
}

fn pe_parse_headers() {
    let data = mpf_pe::testing::build_test_pe64();
    let pe = mpf_pe::PeImage::parse(&data).unwrap();
    assert_eq!(pe.machine(), mpf_pe::MACHINE_AMD64, "machine wrong");
    assert!(pe.is_64bit(), "not PE32+");
    assert_eq!(pe.size_of_image(), 0x2000, "size of image wrong");
}

fn pe_tables() {
    let data = mpf_pe::testing::build_test_pe64();
    let pe = mpf_pe::PeImage::parse(&data).unwrap();
    let exports = pe.exports().unwrap();
    let imports = pe.imports().unwrap();
    let relocs = pe.relocations().unwrap();
    let delay = pe.delay_imports().unwrap();
    assert_eq!(exports.len(), 1, "exports wrong");
    assert_eq!(exports[0].name, "TestFunc", "export name wrong");
    assert_eq!(imports.len(), 1, "imports wrong");
    assert_eq!(imports[0].function, "BaseFunc", "import name wrong");
    assert_eq!(relocs.len(), 1, "relocs wrong");
    assert_eq!(relocs[0].entries.len(), 1, "reloc entries wrong");
    assert_eq!(relocs[0].entries[0].reloc_type, 10, "reloc type wrong");
    assert!(pe.tls_directory().unwrap().is_some(), "tls missing");
    assert_eq!(delay.len(), 1, "delay wrong");
    assert_eq!(delay[0].dll, "DELAY.dll", "delay dll wrong");
}

fn pe_mapped() {
    let file = mpf_pe::testing::build_test_pe64();
    let mut mapped = vec![0u8; 0x2000];
    mapped[..0x200].copy_from_slice(&file[..0x200]);
    mapped[0x1000..0x1300].copy_from_slice(&file[0x200..0x500]);
    let pe = mpf_pe::PeImage::parse_mapped(&mapped).unwrap();
    assert_eq!(pe.exports().unwrap()[0].rva, 0x1080, "mapped exports wrong");
}

fn loader_pipeline() {
    let data = mpf_pe::testing::build_test_pe64();
    let mut m = mpf_loader::map_image(&data).unwrap();
    assert_eq!(m.relocate(0x5000_0000), 1, "reloc count wrong");
    let mut resolver = |dll: &str, func: &str, _ord: Option<u16>| {
        (dll == "KERNEL32.dll" && func == "BaseFunc").then_some(0xDEAD_BEEF)
    };
    assert_eq!(m.resolve_imports(&mut resolver), 1, "import resolve wrong");
    let v = u64::from_le_bytes(m.image()[0x1170..0x1178].try_into().unwrap());
    assert_eq!(v, 0xDEAD_BEEF, "IAT not patched");
}

fn winnt_layouts() {
    use core::mem::offset_of;
    assert_eq!(offset_of!(mpf_winnt::Peb, ldr), 0x18, "PEB offset wrong");
    assert_eq!(
        offset_of!(mpf_winnt::Teb, process_environment_block),
        0x60,
        "TEB offset wrong"
    );
}

fn wineboot_prefix() {
    let root = temp_dir("prefix");
    let prefix = mpf_wineboot::init_prefix(&root).unwrap();
    let system = std::fs::read_to_string(prefix.system_reg()).unwrap();
    assert!(
        system.starts_with(mpf_advapi32::REG_HEADER) && system.contains("11.22"),
        "system.reg wrong"
    );
    mpf_advapi32::init_from_prefix(&root).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
}

fn advapi32_registry() {
    use mpf_advapi32::{RegValue, Registry, RootKey};
    let mut reg = Registry::new();
    let key = reg
        .reg_create_key_ex_w(RootKey::LocalMachine, "Software\\MPF")
        .unwrap();
    assert_eq!(
        reg.reg_set_value_ex_w(key, "version", RegValue::String("11.22".into())),
        0,
        "set failed"
    );
    assert_eq!(
        reg.reg_query_value_ex_w(key, "version").unwrap(),
        RegValue::String("11.22".into()),
        "query wrong"
    );
}

fn kernel32_file() {
    use mpf_kernel32::file::*;
    let dir = temp_dir("file");
    std::fs::create_dir_all(&dir).unwrap();
    let path = w(&dir.join("data.txt").to_string_lossy());
    let h = create_file_w(&path, GENERIC_READ | GENERIC_WRITE, true);
    assert_ne!(h, INVALID_HANDLE_VALUE, "create failed");
    write_file(h, b"mpf").unwrap();
    close_handle(h);
    let h = create_file_w(&path, GENERIC_READ, false);
    let mut buf = [0u8; 8];
    let n = read_file(h, &mut buf).unwrap();
    close_handle(h);
    assert_eq!(&buf[..n], b"mpf", "content wrong");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn kernel32_module() {
    use mpf_kernel32::module::*;
    let data = mpf_pe::testing::build_test_pe64();
    let module = mpf_loader::map_image(&data).unwrap();
    let base = module.base();
    let size = module.size_of_image;
    // The module table points into the mapping, so it must outlive the case.
    std::mem::forget(module);
    register_module("mpf_test.dll", base, size);
    set_current_exe(base);
    assert_eq!(
        get_module_handle_w(None) as usize,
        base,
        "current exe wrong"
    );
    assert_eq!(
        get_proc_address(base as *const core::ffi::c_void, "TestFunc"),
        Some(base + 0x1080),
        "get_proc_address wrong"
    );
}

fn kernel32_thread() {
    use mpf_kernel32::thread::*;
    extern "system" fn noop(_p: *mut core::ffi::c_void) -> u32 {
        0
    }
    let h = create_thread(noop, core::ptr::null_mut());
    assert_eq!(wait_for_thread(h, 0), WAIT_OBJECT_0, "wait wrong");
    assert_ne!(get_current_thread_id(), 0, "thread id 0");
}

fn kernel32_process() {
    use mpf_kernel32::process::*;
    assert_eq!(get_current_process_id(), std::process::id(), "pid wrong");
    assert_eq!(get_current_process() as isize, -1, "pseudo handle wrong");
}

fn shfolder_forwarders() {
    use mpf_shfolder::{export_by_name, EXPORTS};

    assert_eq!(EXPORTS.len(), 2, "shfolder exports exactly two names");
    for (name, target) in [
        ("SHGetFolderPathA", "shell32.SHGetFolderPathA"),
        ("SHGetFolderPathW", "shell32.SHGetFolderPathW"),
    ] {
        let export = export_by_name(name).expect("spec export must be found");
        assert_eq!(export.forward, target, "{name} must forward to {target}");
        assert_eq!(export.args.len(), 5, "{name} takes five arguments");
    }
    assert_eq!(
        export_by_name("SHGetFolderPathEx"),
        None,
        "non-spec name is absent"
    );
}

fn d3d8thk_stub_exports() {
    use mpf_d3d8thk::{export_stub, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS};

    assert_eq!(EXPORTS.len(), 56, "d3d8thk.spec has 56 stub exports");
    for name in [
        "OsThunkD3dContextCreate",
        "OsThunkDdBlt",
        "OsThunkDdWaitForVerticalBlank",
    ] {
        let stub = export_stub(name).expect("spec export must resolve to its stub");
        assert_eq!(stub.code, EXCEPTION_WINE_STUB, "{name} exception code");
        assert_eq!(
            stub.flags, EXCEPTION_NONCONTINUABLE,
            "{name} exception flags"
        );
        assert_eq!(stub.module, "d3d8thk.dll", "{name} module");
        assert_eq!(stub.function, name, "{name} function identity");
    }
    assert_eq!(
        export_stub("OsThunkUnknown"),
        None,
        "unknown name is absent"
    );
}

fn profapi_ordinal_stubs() {
    use mpf_profapi::{is_export, stub_for_ordinal, StubFunction, EXPORTS};

    assert_eq!(
        EXPORTS,
        [101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,],
        "profapi exports ordinals 101 through 117"
    );
    assert!(
        !is_export("GetUserProfileDirectoryW"),
        "profapi entries are ordinal-only"
    );
    for ordinal in [101, 109, 117] {
        let stub = stub_for_ordinal(ordinal).expect("spec ordinal must resolve to a stub");
        assert_eq!(stub.module, "profapi.dll", "ordinal {ordinal} module");
        assert_eq!(
            stub.function,
            StubFunction::Ordinal(ordinal),
            "ordinal identity"
        );
    }
    assert!(
        stub_for_ordinal(118).is_err(),
        "unexported ordinal must return an error"
    );
}

fn sfc_os_exports() {
    use mpf_sfc_os::{
        export_kind, sfc_close, sfc_get_next_protected_file, sfc_is_key_protected, ExportKind,
        ERROR_INVALID_HANDLE, ERROR_NO_MORE_FILES, EXCEPTION_WINE_STUB,
    };

    assert_eq!(
        export_kind("SfcClose"),
        Some(ExportKind::Stub),
        "SfcClose is a stub"
    );
    let stub = sfc_close();
    assert_eq!(stub.code, EXCEPTION_WINE_STUB, "SfcClose exception code");
    assert_eq!(stub.module, "sfc_os.dll", "SfcClose module");
    assert_eq!(stub.function, "SfcClose", "SfcClose function identity");
    assert_eq!(
        sfc_get_next_protected_file().last_error,
        Some(ERROR_NO_MORE_FILES),
        "no protected files remain"
    );
    assert_eq!(
        sfc_is_key_protected(false).last_error,
        Some(ERROR_INVALID_HANDLE),
        "null registry key returns invalid handle"
    );
}

fn rasdlg_exports() {
    use mpf_rasdlg::{export_kind, ras_dial_dlg_w, ras_entry_dlg_w, ExportKind};

    assert_eq!(export_kind("RasEntryDlgW"), Some(ExportKind::Stdcall));
    assert!(!ras_entry_dlg_w(), "RasEntryDlgW returns FALSE");
    assert_eq!(export_kind("RasDialDlgW"), Some(ExportKind::Stub));
    let stub = ras_dial_dlg_w();
    assert_eq!(
        stub.code,
        mpf_rasdlg::EXCEPTION_WINE_STUB,
        "RasDialDlgW exception code"
    );
    assert_eq!(stub.module, "rasdlg.dll", "RasDialDlgW module");
    assert_eq!(
        stub.function, "RasDialDlgW",
        "RasDialDlgW function identity"
    );
}

/// Conformance cases seeded from Wine's `dlls/cryptxml/tests/cryptxml.c`.
fn cryptxml_stub_exports() {
    use mpf_cryptxml::{stub_fault, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS};

    assert_eq!(STUB_EXPORTS.len(), 13, "cryptxml.spec has 13 stub exports");
    for name in STUB_EXPORTS {
        let stub = stub_fault(name).expect("spec export must resolve to its stub");
        assert_eq!(stub.code, EXCEPTION_WINE_STUB, "{name} exception code");
        assert_eq!(
            stub.flags, EXCEPTION_NONCONTINUABLE,
            "{name} exception flags"
        );
        assert_eq!(stub.module, "cryptxml.dll", "{name} module");
        assert_eq!(stub.function, name, "{name} function identity");
    }
    assert_eq!(
        stub_fault("CryptXmlOpenToDecode"),
        None,
        "non-stub export 'CryptXmlOpenToDecode' should not be a stub"
    );
}

/// Conformance case seeded from Wine's `dlls/dataexchange/probes/dataexchange.c`.
///
/// The probe loads Wine's `dataexchange.dll` and calls `DllGetClassObject`, which
/// always returns `CLASS_E_CLASSNOTAVAILABLE`.
fn dataexchange_oracle_output() {
    assert_eq!(
        mpf_dataexchange::oracle_expected_output(),
        "class_object=0x80040111",
        "dataexchange DllGetClassObject must return CLASS_E_CLASSNOTAVAILABLE"
    );
}

/// Seeded from `D3DXColorTest` and `D3DXFresnelTest` in Wine's `dlls/d3dx9_36/tests/math.c`.
/// Only the expectations Wine checks with a tolerance of 0 ULPs are compared exactly; the
/// others stay within the test's ULP bound by allowing one float step.
fn d3dx9_36_color_and_fresnel() {
    use mpf_d3dx9_36::{fresnel_term, Color};

    fn rgba(c: Color) -> [f32; 4] {
        [c.r, c.g, c.b, c.a]
    }
    fn near(got: [f32; 4], expected: [f32; 4]) {
        for (g, e) in got.into_iter().zip(expected) {
            assert!(
                g.to_bits().abs_diff(e.to_bits()) <= 1,
                "{got:?} != {expected:?}"
            );
        }
    }

    let color = Color {
        r: 0.2,
        g: 0.75,
        b: 0.41,
        a: 0.93,
    };
    let color1 = Color {
        r: 0.6,
        g: 0.55,
        b: 0.23,
        a: 0.82,
    };
    let color2 = Color {
        r: 0.3,
        g: 0.5,
        b: 0.76,
        a: 0.11,
    };
    let scale = 0.3;

    near(rgba(color1 + color2), [0.9, 1.05, 0.99, 0.93]);
    assert_eq!(
        rgba(color.adjust_contrast(scale)),
        [0.41, 0.575, 0.473, 0.93]
    );
    assert_eq!(rgba(color.lerp(color1, scale)), [0.32, 0.69, 0.356, 0.897]);
    assert_eq!(rgba(color1.modulate(color2)), [0.18, 0.275, 0.1748, 0.0902]);
    near(rgba(color.negative()), [0.8, 0.25, 0.59, 0.93]);
    near(rgba(color.scale(scale)), [0.06, 0.225, 0.123, 0.279]);
    near(rgba(color.subtract(color2)), [-0.1, 0.25, -0.35, 0.82]);
    assert_eq!(Color::from_argb(0x1234_5678).to_argb(), 0x1234_5678);

    let fresnel = fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `compare_float` of Wine's `dlls/d3dx9_36/tests/math.c`: the ULP distance between `f` and `g`,
/// with negative floats mapped below zero so that the distance crosses zero correctly.
fn d3dx9_36_ulps(f: f32, g: f32) -> u32 {
    fn order(v: f32) -> i32 {
        let x = v.to_bits() as i32;
        if x < 0 {
            i32::MIN.wrapping_sub(x)
        } else {
            x
        }
    }
    order(f).wrapping_sub(order(g)).unsigned_abs()
}

fn d3dx9_36_near(expected: &[f32], got: &[f32], ulps: u32) {
    let close = expected
        .iter()
        .zip(got)
        .all(|(e, g)| d3dx9_36_ulps(*e, *g) <= ulps);
    assert!(close, "{got:?} != {expected:?} (more than {ulps} ulps)");
}

fn d3dx9_36_matrix_near(expected: [[f32; 4]; 4], got: mpf_d3dx9_36::Matrix, ulps: u32) {
    d3dx9_36_near(&expected.concat(), &got.m.concat(), ulps);
}

// Wine's `D3DX_PI` is `((FLOAT)3.141592654)`, which rounds to the same f32 as `consts::PI`.
const D3DX_PI: f32 = core::f32::consts::PI;

/// Seeded from `D3DXMatrixTest` in Wine's `dlls/d3dx9_36/tests/math.c`: the look-at calls.
fn d3dx9_36_matrix_look_at() {
    use mpf_d3dx9_36::{Matrix, Vec3};

    let eye = Vec3 {
        x: 8.0,
        y: -5.0,
        z: 5.75,
    };
    let at = Vec3 {
        x: -2.0,
        y: 13.0,
        z: -9.0,
    };
    let up = Vec3 {
        x: 1.0,
        y: -3.0,
        z: 7.0,
    };
    d3dx9_36_matrix_near(
        [
            [-0.82246518, -0.40948939, -0.39480308, 0.0],
            [-0.55585691, 0.43128574, 0.71064550, 0.0],
            [-0.12072885, 0.80393475, -0.58233452, 0.0],
            [4.4946337, 0.80971903, 10.060076, 1.0],
        ],
        Matrix::look_at_lh(eye, at, up),
        32,
    );
    d3dx9_36_matrix_near(
        [
            [0.82246518, -0.40948939, 0.39480308, 0.0],
            [0.55585691, 0.43128574, -0.71064550, 0.0],
            [0.12072885, 0.80393475, 0.58233452, 0.0],
            [-4.4946337, 0.80971903, -10.060076, 1.0],
        ],
        Matrix::look_at_rh(eye, at, up),
        32,
    );
}

/// Seeded from `D3DXMatrixTest` in Wine's `dlls/d3dx9_36/tests/math.c`: the orthographic and
/// perspective projection calls.
fn d3dx9_36_matrix_projection() {
    use mpf_d3dx9_36::Matrix;

    d3dx9_36_matrix_near(
        [
            [0.8, 0.0, 0.0, 0.0],
            [0.0, 0.27027027, 0.0, 0.0],
            [0.0, 0.0, -0.15151515, 0.0],
            [0.0, 0.0, -0.48484848, 1.0],
        ],
        Matrix::ortho_lh(2.5, 7.4, -3.2, -9.8),
        16,
    );
    d3dx9_36_matrix_near(
        [
            [0.8, 0.0, 0.0, 0.0],
            [0.0, 0.27027027, 0.0, 0.0],
            [0.0, 0.0, 0.15151515, 0.0],
            [0.0, 0.0, -0.48484848, 1.0],
        ],
        Matrix::ortho_rh(2.5, 7.4, -3.2, -9.8),
        16,
    );
    d3dx9_36_matrix_near(
        [
            [3.6363636, 0.0, 0.0, 0.0],
            [0.0, 0.18018018, 0.0, 0.0],
            [0.0, 0.0, -0.0456621, 0.0],
            [-1.7272727, -0.56756757, 0.42465753, 1.0],
        ],
        Matrix::ortho_off_center_lh(0.2, 0.75, -2.4, 8.7, 9.3_f64 as f32, -12.6_f64 as f32),
        32,
    );
    d3dx9_36_matrix_near(
        [
            [3.6363636, 0.0, 0.0, 0.0],
            [0.0, 0.18018018, 0.0, 0.0],
            [0.0, 0.0, 0.0456621, 0.0],
            [-1.7272727, -0.56756757, 0.42465753, 1.0],
        ],
        Matrix::ortho_off_center_rh(0.2, 0.75, -2.4, 8.7, 9.3_f64 as f32, -12.6_f64 as f32),
        32,
    );
    d3dx9_36_matrix_near(
        [
            [13.288858, 0.0, 0.0, 0.0],
            [0.0, 9.9666444, 0.0, 0.0],
            [0.0, 0.0, 0.78378378, 1.0],
            [0.0, 0.0, 1.8810811, 0.0],
        ],
        Matrix::perspective_fov_lh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    d3dx9_36_matrix_near(
        [
            [13.288858, 0.0, 0.0, 0.0],
            [0.0, 9.9666444, 0.0, 0.0],
            [0.0, 0.0, -0.78378378, -1.0],
            [0.0, 0.0, 1.8810811, 0.0],
        ],
        Matrix::perspective_fov_rh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    d3dx9_36_matrix_near(
        [
            [-24.0, 0.0, 0.0, 0.0],
            [0.0, -6.4, 0.0, 0.0],
            [0.0, 0.0, 0.78378378, 1.0],
            [0.0, 0.0, 1.8810811, 0.0],
        ],
        Matrix::perspective_lh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    d3dx9_36_matrix_near(
        [
            [-24.0, 0.0, 0.0, 0.0],
            [0.0, -6.4, 0.0, 0.0],
            [0.0, 0.0, -0.78378378, -1.0],
            [0.0, 0.0, 1.8810811, 0.0],
        ],
        Matrix::perspective_rh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    d3dx9_36_matrix_near(
        [
            [11.636364, 0.0, 0.0, 0.0],
            [0.0, 0.57657658, 0.0, 0.0],
            [-1.7272727, -0.56756757, 0.84079602, 1.0],
            [0.0, 0.0, -2.6905473, 0.0],
        ],
        Matrix::perspective_off_center_lh(0.2, 0.75, -2.4, 8.7, 3.2, -16.9),
        8,
    );
    d3dx9_36_matrix_near(
        [
            [11.636364, 0.0, 0.0, 0.0],
            [0.0, 0.57657658, 0.0, 0.0],
            [1.7272727, 0.56756757, -0.84079602, -1.0],
            [0.0, 0.0, -2.6905473, 0.0],
        ],
        Matrix::perspective_off_center_rh(0.2, 0.75, -2.4, 8.7, 3.2, -16.9),
        8,
    );
}

/// Seeded from `D3DXMatrixTest` in Wine's `dlls/d3dx9_36/tests/math.c`: the axis, quaternion
/// and yaw-pitch-roll rotation calls.
fn d3dx9_36_matrix_rotation() {
    use mpf_d3dx9_36::{Matrix, Quaternion, Vec3};

    let angle = D3DX_PI / 3.0;
    d3dx9_36_matrix_near(
        [
            [0.50847453, 0.76380461, 0.39756277, 0.0],
            [-0.81465209, 0.57627118, -0.065219201, 0.0],
            [-0.27891868, -0.29071301, 0.91525424, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        Matrix::rotation_axis(
            Vec3 {
                x: 1.0,
                y: -3.0,
                z: 7.0,
            },
            angle,
        ),
        32,
    );
    d3dx9_36_matrix_near(
        [
            [-129.0, -162.0, -74.0, 0.0],
            [146.0, -99.0, -78.0, 0.0],
            [102.0, -34.0, -33.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        Matrix::rotation_quaternion(Quaternion {
            x: 1.0,
            y: -4.0,
            z: 7.0,
            w: -11.0,
        }),
        0,
    );
    d3dx9_36_matrix_near(
        [
            [0.88877726, 0.091874748, -0.44903678, 0.0],
            [0.35171318, 0.49148652, 0.79670501, 0.0],
            [0.29389259, -0.86602545, 0.40450847, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        Matrix::rotation_yaw_pitch_roll(3.0 * angle / 5.0, angle, 3.0 * angle / 17.0),
        64,
    );
}

/// Seeded from `D3DXMatrixTest` in Wine's `dlls/d3dx9_36/tests/math.c`: the translation-only,
/// identity and full `D3DXMatrixTransformation` calls.
fn d3dx9_36_matrix_transformation() {
    use mpf_d3dx9_36::{Matrix, Quaternion, Vec3};

    let last = Vec3 {
        x: 9.7,
        y: -8.6_f64 as f32,
        z: 1.3,
    };
    d3dx9_36_matrix_near(
        Matrix::identity().m,
        Matrix::transformation(None, None, None, None, None, None),
        0,
    );
    d3dx9_36_matrix_near(
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [9.7, -8.6, 1.3, 1.0],
        ],
        Matrix::transformation(None, None, None, None, None, Some(last)),
        0,
    );
    d3dx9_36_matrix_near(
        [
            [-0.2148, 1.3116, 0.4752, 0.0],
            [0.9504, -0.8836, 0.9244, 0.0],
            [1.0212, 0.1936, -1.3588, 0.0],
            [9.7, -8.6, 1.3, 1.0],
        ],
        Matrix::transformation(
            None,
            None,
            None,
            None,
            Some(Quaternion {
                x: 0.87,
                y: 0.65,
                z: 0.43,
                w: 0.21,
            }),
            Some(last),
        ),
        8,
    );
}

/// Seeded from `test_Matrix_Transformation2D` in Wine's `dlls/d3dx9_36/tests/math.c`.
fn d3dx9_36_matrix_transformation_2d() {
    use mpf_d3dx9_36::{Matrix, Vec2};

    let sca_rot = 5.0 * D3DX_PI / 4.0;
    let rot = D3DX_PI / 3.0;
    d3dx9_36_matrix_near(
        [
            [-4.245192, 7.647113, 0.0, 0.0],
            [-0.147116, 8.745192, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [45.265373, -13.401899, 0.0, 1.0],
        ],
        Matrix::transformation_2d(
            Some(Vec2 { x: 9.0, y: -5.0 }),
            sca_rot,
            Some(Vec2 { x: 12.0, y: -3.0 }),
            Some(Vec2 { x: 3.0, y: 4.0 }),
            rot,
            Some(Vec2 { x: -6.0, y: 7.0 }),
        ),
        64,
    );
    d3dx9_36_matrix_near(
        [
            [0.5, 0.866025, 0.0, 0.0],
            [-0.866025, 0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-6.0, 7.0, 0.0, 1.0],
        ],
        Matrix::transformation_2d(
            Some(Vec2 { x: 9.0, y: -5.0 }),
            sca_rot,
            None,
            None,
            rot,
            Some(Vec2 { x: -6.0, y: 7.0 }),
        ),
        8,
    );
    d3dx9_36_matrix_near(
        [
            [0.5, 0.866025, 0.0, 0.0],
            [-0.866025, 0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        Matrix::transformation_2d(None, sca_rot, None, None, rot, None),
        8,
    );
}

/// Seeded from `test_Matrix_Decompose` in Wine's `dlls/d3dx9_36/tests/math.c`.
fn d3dx9_36_matrix_decompose() {
    use mpf_d3dx9_36::{Matrix, Vec3};

    let pm = Matrix {
        m: [
            [-9.23879206e-01, 2.70598471e-01, -2.70598441e-01, 0.0],
            [-2.70598412e-01, 3.80604863e-02, 9.61939573e-01, 0.0],
            [2.70598441e-01, 9.61939573e-01, 3.80603075e-02, 0.0],
            [-5.0, 0.0, 10.0, 1.0],
        ],
    };
    let (scale, rotation, translation) = pm.decompose();
    d3dx9_36_near(
        &[scale.x, scale.y, scale.z],
        &[9.99999881e-01, 9.99999881e-01, 9.99999881e-01],
        1,
    );
    let rotation = rotation.expect("non-zero scale");
    d3dx9_36_near(
        &[rotation.x, rotation.y, rotation.z, rotation.w],
        &[
            2.14862776e-08,
            6.93519890e-01,
            6.93519890e-01,
            1.95090637e-01,
        ],
        1,
    );
    d3dx9_36_near(
        &[translation.x, translation.y, translation.z],
        &[-5.0, 0.0, 10.0],
        0,
    );

    let pm = Matrix {
        m: [
            [-2.255813, 1.302327, 1.488371, 0.0],
            [1.302324, -0.7209296, 2.604651, 0.0],
            [1.488373, 2.60465, -0.02325551, 0.0],
            [1.0, 2.0, 3.0, 1.0],
        ],
    };
    let (scale, rotation, translation) = pm.decompose();
    d3dx9_36_near(
        &[scale.x, scale.y, scale.z],
        &[2.99999928, 2.99999905, 2.99999952],
        0,
    );
    let rotation = rotation.expect("non-zero scale");
    d3dx9_36_near(
        &[rotation.x, rotation.y, rotation.z, rotation.w],
        &[
            3.52180451e-01,
            6.16315663e-01,
            7.04360664e-01,
            3.38489343e-07,
        ],
        2,
    );
    d3dx9_36_near(
        &[translation.x, translation.y, translation.z],
        &[1.0, 2.0, 3.0],
        0,
    );

    let (scale, rotation, translation) = Matrix::scaling(0.0, 2.0, 3.0).decompose();
    assert_eq!(
        scale,
        Vec3 {
            x: 0.0,
            y: 2.0,
            z: 3.0,
        }
    );
    assert!(rotation.is_none());
    assert_eq!(
        translation,
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    );
}

/// Seeded from `test_matrix_stack` in Wine's `dlls/d3dx9_36/tests/math.c`.
fn d3dx9_36_matrix_stack() {
    use mpf_d3dx9_36::{Matrix, MatrixStack};

    let mat1 = Matrix {
        m: std::array::from_fn(|i| std::array::from_fn(|j| (4 * i + j + 1) as f32)),
    };
    let mat2 = Matrix {
        m: std::array::from_fn(|i| std::array::from_fn(|j| (4 * i + j + 17) as f32)),
    };
    let identity = Matrix::identity();

    let mut stack = MatrixStack::new();
    stack.pop();
    stack.push();
    assert_eq!(stack.top(), identity);
    stack.push();
    stack.load_matrix(mat1);
    assert_eq!(stack.top(), mat1);
    stack.push();
    assert_eq!(stack.top(), mat1);
    stack.load_matrix(mat2);
    assert_eq!(stack.top(), mat2);
    stack.push();
    assert_eq!(stack.top(), mat2);
    stack.load_identity();
    assert_eq!(stack.top(), identity);
    stack.pop();
    assert_eq!(stack.top(), mat2);
    stack.pop();
    assert_eq!(stack.top(), mat1);
    stack.pop();
    assert_eq!(stack.top(), identity);
    stack.pop();
    assert_eq!(stack.top(), identity);
}

fn d3dx9_36_vec3_near(expected: [f32; 3], got: mpf_d3dx9_36::Vec3, ulps: u32) {
    d3dx9_36_near(&expected, &[got.x, got.y, got.z], ulps);
}

fn d3dx9_36_vec3(x: f32, y: f32, z: f32) -> mpf_d3dx9_36::Vec3 {
    mpf_d3dx9_36::Vec3 { x, y, z }
}

fn d3dx9_36_vec3_scalar() {
    use mpf_d3dx9_36::Vec3;

    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let v = d3dx9_36_vec3(2.0, -3.0, -4.0);
    d3dx9_36_vec3_near([11.0, 3.0, -2.0], u + v, 0);
    d3dx9_36_vec3_near([-58.5, -39.0, -13.0], u.scale(-6.5), 0);
    d3dx9_36_vec3_near([54.5, 64.5, 41.0], u.lerp(v, -6.5), 0);
    d3dx9_36_vec3_near([9.0, 6.0, 2.0], u.maximize(v), 0);
    d3dx9_36_vec3_near([2.0, -3.0, -4.0], u.minimize(v), 0);
    assert_eq!(u.length_sq().to_bits(), 121.0f32.to_bits());
    let nan = f32::NAN;
    let _ = Vec3 {
        x: nan,
        y: nan,
        z: nan,
    }
    .maximize(u);
}

fn d3dx9_36_vec3_cross_dot_length_normalize_subtract() {
    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let v = d3dx9_36_vec3(2.0, -3.0, -4.0);
    let cross = u.cross(v);
    d3dx9_36_vec3_near([-18.0, 40.0, -39.0], cross, 0);
    d3dx9_36_vec3_near([-277.0, -150.0, -26.0], cross.cross(v), 0);
    d3dx9_36_vec3_near([7.0, 9.0, 6.0], u.subtract(v), 0);
    assert_eq!(u.dot(v).to_bits(), (-8.0f32).to_bits());
    assert_eq!(u.length().to_bits(), 11.0f32.to_bits());
    d3dx9_36_vec3_near([9.0 / 11.0, 6.0 / 11.0, 2.0 / 11.0], u.normalize(), 1);
    d3dx9_36_vec3_near([0.0, 0.0, 0.0], d3dx9_36_vec3(0.0, 0.0, 0.0).normalize(), 0);
}

fn d3dx9_36_vec3_interpolation() {
    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let v = d3dx9_36_vec3(2.0, -3.0, -4.0);
    let w = d3dx9_36_vec3(3.0, -5.0, 7.0);
    let x = d3dx9_36_vec3(4.0, 1.0, 11.0);
    d3dx9_36_vec3_near([-35.0, -67.0, 15.0], u.bary_centric(v, w, 2.0, 5.0), 0);
    d3dx9_36_vec3_near([1458.0, 22.1875, 4141.375], u.catmull_rom(v, w, x, -6.5), 0);
    d3dx9_36_vec3_near([-6045.75, -6650.0, 1358.875], u.hermite(v, w, x, -6.5), 0);
}

fn d3dx9_36_vec3_matrix() -> mpf_d3dx9_36::Matrix {
    mpf_d3dx9_36::Matrix {
        m: std::array::from_fn(|i| std::array::from_fn(|j| (4 * i + j + 1) as f32)),
    }
}

fn d3dx9_36_vec3_transform() {
    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let mat = d3dx9_36_vec3_matrix();
    let got = u.transform(mat);
    d3dx9_36_near(
        &[70.0, 88.0, 106.0, 124.0],
        &[got.x, got.y, got.z, got.w],
        0,
    );
    d3dx9_36_vec3_near(
        [70.0 / 124.0, 88.0 / 124.0, 106.0 / 124.0],
        u.transform_coord(mat),
        1,
    );
    d3dx9_36_vec3_near([57.0, 74.0, 91.0], u.transform_normal(mat), 0);
}

fn d3dx9_36_vec3_project_unproject_matrices() -> (
    mpf_d3dx9_36::Matrix,
    mpf_d3dx9_36::Matrix,
    mpf_d3dx9_36::Matrix,
) {
    use mpf_d3dx9_36::Matrix;
    let view = Matrix {
        m: [
            [10.0, 5.0, 7.0, 8.0],
            [11.0, 20.0, 16.0, 33.0],
            [19.0, -21.0, 30.0, 43.0],
            [2.0, 3.0, -4.0, -40.0],
        ],
    };
    let world = Matrix {
        m: [
            [21.0, 2.0, 3.0, 4.0],
            [5.0, 23.0, 7.0, 8.0],
            [-8.0, -7.0, 25.0, -5.0],
            [-4.0, -3.0, -2.0, 27.0],
        ],
    };
    let projection = Matrix::perspective_fov_lh(D3DX_PI / 4.0, 20.0 / 17.0, 1.0, 1000.0);
    (projection, view, world)
}

fn d3dx9_36_viewport() -> mpf_d3dx9_36::Viewport {
    mpf_d3dx9_36::Viewport {
        x: 10,
        y: 5,
        width: 800,
        height: 680,
        min_z: 0.2,
        max_z: 0.9,
    }
}

fn d3dx9_36_vec3_project() {
    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let (proj, view, world) = d3dx9_36_vec3_project_unproject_matrices();
    let vp = Some(d3dx9_36_viewport());
    d3dx9_36_vec3_near(
        [1135.721924, 147.086914, 0.153412],
        u.project(vp, Some(proj), Some(view), Some(world)),
        32,
    );
    d3dx9_36_vec3_near(
        [1135.721924, 147.086914, 0.153412],
        u.project(vp, Some(proj), Some(world.multiply(view)), None),
        32,
    );
    d3dx9_36_vec3_near(
        [1135.721924, 147.086914, 0.153412],
        u.project(vp, None, Some(view.multiply(proj)), Some(world)),
        32,
    );
    d3dx9_36_vec3_near(
        [1135.721924, 147.086914, 0.153412],
        u.project(vp, Some(proj), None, Some(world.multiply(view))),
        32,
    );
    d3dx9_36_vec3_near([4010.0, -1695.0, 1.6], u.project(vp, None, None, None), 2);
    d3dx9_36_vec3_near(
        [1.814305, 0.582097, -0.066555],
        u.project(None, Some(proj), Some(view), Some(world)),
        64,
    );
}

fn d3dx9_36_vec3_unproject() {
    let u = d3dx9_36_vec3(9.0, 6.0, 2.0);
    let (proj, view, world) = d3dx9_36_vec3_project_unproject_matrices();
    let vp = Some(d3dx9_36_viewport());
    d3dx9_36_vec3_near(
        [-2.913411, 1.593215, 0.380724],
        u.unproject(vp, Some(proj), Some(view), Some(world)),
        16,
    );
    d3dx9_36_vec3_near(
        [-2.913411, 1.593215, 0.380724],
        u.unproject(vp, Some(proj), Some(world.multiply(view)), None),
        16,
    );
    d3dx9_36_vec3_near(
        [-2.913411, 1.593215, 0.380724],
        u.unproject(vp, None, Some(view.multiply(proj)), Some(world)),
        32,
    );
    d3dx9_36_vec3_near(
        [-2.913411, 1.593215, 0.380724],
        u.unproject(vp, Some(proj), None, Some(world.multiply(view))),
        16,
    );
    d3dx9_36_vec3_near(
        [-1.0025, 0.997059, 2.571429],
        u.unproject(vp, None, None, None),
        4,
    );
    d3dx9_36_vec3_near(
        [-11.018396, 3.218991, 1.380329],
        u.unproject(None, Some(proj), Some(view), Some(world)),
        8,
    );
}

fn d3dx9_36_vec_array_input() -> Vec<u8> {
    (0..5)
        .flat_map(|i| {
            let float_index = i as f32;
            [
                float_index,
                5.0 - float_index,
                float_index,
                5.0 - float_index,
            ]
            .into_iter()
            .flat_map(f32::to_le_bytes)
        })
        .collect()
}

fn d3dx9_36_vec_array_near(out: &[u8], expected: &[[f32; 4]; 5], ulps: u32) {
    let read = |slot: usize, component: usize| {
        f32::from_le_bytes(
            out[slot * 16 + component * 4..slot * 16 + component * 4 + 4]
                .try_into()
                .unwrap(),
        )
    };
    for (i, row) in expected.iter().enumerate() {
        for (c, e) in row.iter().enumerate() {
            let got = read(i + 1, c);
            assert!(
                d3dx9_36_ulps(*e, got) <= ulps,
                "slot {}, component {c}: {got} != {e}",
                i + 1
            );
        }
    }
    assert!(out[..16].iter().chain(&out[96..112]).all(|&b| b == 0));
}

fn d3dx9_36_vec_arrays() {
    use mpf_d3dx9_36::*;
    let input = d3dx9_36_vec_array_input();
    let matrix = d3dx9_36_vec3_matrix();
    let mut out = [0u8; 112];
    vec2_transform_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [38.0, 44.0, 50.0, 56.0],
            [34.0, 40.0, 46.0, 52.0],
            [30.0, 36.0, 42.0, 48.0],
            [26.0, 32.0, 38.0, 44.0],
            [22.0, 28.0, 34.0, 40.0],
        ],
        0,
    );
    out.fill(0);
    vec2_transform_coord_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [0.678571403, 0.785714269, 0.0, 0.0],
            [0.653846204, 0.769230783, 0.0, 0.0],
            [0.625, 0.75, 0.0, 0.0],
            [0.590909123, 0.727272749, 0.0, 0.0],
            [0.549999952, 0.699999928, 0.0, 0.0],
        ],
        1,
    );
    out.fill(0);
    vec2_transform_normal_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [25.0, 30.0, 0.0, 0.0],
            [21.0, 26.0, 0.0, 0.0],
            [17.0, 22.0, 0.0, 0.0],
            [13.0, 18.0, 0.0, 0.0],
            [9.0, 14.0, 0.0, 0.0],
        ],
        0,
    );
    out.fill(0);
    vec3_transform_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [38.0, 44.0, 50.0, 56.0],
            [43.0, 50.0, 57.0, 64.0],
            [48.0, 56.0, 64.0, 72.0],
            [53.0, 62.0, 71.0, 80.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        0,
    );
    out.fill(0);
    vec3_transform_coord_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [0.678571403, 0.785714269, 0.892857075, 0.0],
            [0.67187494, 0.78124994, 0.89062494, 0.0],
            [0.666666627, 0.777777731, 0.888888836, 0.0],
            [0.662499964, 0.774999976, 0.887499928, 0.0],
            [0.659090877, 0.772727251, 0.886363566, 0.0],
        ],
        1,
    );
    out.fill(0);
    vec3_transform_normal_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [25.0, 30.0, 35.0, 0.0],
            [30.0, 36.0, 42.0, 0.0],
            [35.0, 42.0, 49.0, 0.0],
            [40.0, 48.0, 56.0, 0.0],
            [45.0, 54.0, 63.0, 0.0],
        ],
        0,
    );
    let (proj, view, world) = d3dx9_36_vec3_project_unproject_matrices();
    let vp = Some(d3dx9_36_viewport());
    out.fill(0);
    vec3_project_array(
        &mut out[16..],
        16,
        &input,
        16,
        vp,
        Some(proj),
        Some(view),
        Some(world),
        5,
    );
    d3dx9_36_vec_array_near(
        &out,
        &[
            [1089.5542, -226.590622, 0.215272754, 0.0],
            [1068.90344, 103.085144, 0.18304956, 0.0],
            [1051.77905, 376.46228, 0.15632908, 0.0],
            [1037.34888, 606.827393, 0.133812696, 0.0],
            [1025.02356, 803.591248, 0.114580572, 0.0],
        ],
        8,
    );
    out.fill(0);
    vec3_unproject_array(
        &mut out[16..],
        16,
        &input,
        16,
        vp,
        Some(proj),
        Some(view),
        Some(world),
        5,
    );
    d3dx9_36_vec_array_near(
        &out,
        &[
            [-6.12403107, 3.22536016, 0.620571136, 0.0],
            [-3.80710936, 2.04657936, 0.446894377, 0.0],
            [-2.92283988, 1.59668946, 0.380609393, 0.0],
            [-2.45622563, 1.35928988, 0.345631927, 0.0],
            [-2.16789746, 1.21259713, 0.324018806, 0.0],
        ],
        4,
    );
    out.fill(0);
    vec4_transform_array(&mut out[16..], 16, &input, 16, matrix, 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [90.0, 100.0, 110.0, 120.0],
            [82.0, 92.0, 102.0, 112.0],
            [74.0, 84.0, 94.0, 104.0],
            [66.0, 76.0, 86.0, 96.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        0,
    );
}

/// `D3DXMatrixAffineTransformation` of Wine's `D3DXMatrixTest` in `dlls/d3dx9_36/tests/math.c`:
/// a full call with a center and a translation, and a call without a rotation.
fn d3dx9_36_affine_transformation() {
    use mpf_d3dx9_36::{Matrix, Quaternion, Vec3};

    let at = Vec3 {
        x: -2.0,
        y: 13.0,
        z: -9.0,
    };
    let axis = Vec3 {
        x: 1.0,
        y: -3.0,
        z: 7.0,
    };
    let rotation = Quaternion {
        x: 1.0,
        y: -4.0,
        z: 7.0,
        w: -11.0,
    };
    d3dx9_36_matrix_near(
        [
            [-459.239990, -576.719971, -263.440002, 0.0],
            [519.760010, -352.440002, -277.679993, 0.0],
            [363.119995, -121.040001, -117.479996, 0.0],
            [-1239.0, 667.0, 567.0, 1.0],
        ],
        Matrix::affine_transformation(3.56, Some(at), Some(rotation), Some(axis)),
        0,
    );
    d3dx9_36_matrix_near(
        [
            [3.56, 0.0, 0.0, 0.0],
            [0.0, 3.56, 0.0, 0.0],
            [0.0, 0.0, 3.56, 0.0],
            [1.0, -3.0, 7.0, 1.0],
        ],
        Matrix::affine_transformation(3.56, None, None, Some(axis)),
        0,
    );
}

/// `D3DXMatrixAffineTransformation2D` of Wine's `test_Matrix_AffineTransformation2D` in
/// `dlls/d3dx9_36/tests/math.c`: a center and a translation, a translation alone, a center
/// alone, and neither.
fn d3dx9_36_affine_transformation_2d() {
    use mpf_d3dx9_36::{Matrix, Vec2};

    let angle = D3DX_PI / 3.0;
    let center = Vec2 { x: 3.0, y: 4.0 };
    let translation = Vec2 { x: -6.0, y: 7.0 };
    d3dx9_36_matrix_near(
        [
            [10.0, 17.320507, 0.0, 0.0],
            [-17.320507, 10.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-1.035898, 6.401924, 0.0, 1.0],
        ],
        Matrix::affine_transformation_2d(20.0, Some(center), angle, Some(translation)),
        2,
    );
    d3dx9_36_matrix_near(
        [
            [10.0, 17.320507, 0.0, 0.0],
            [-17.320507, 10.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [4.964102, -0.598076, 0.0, 1.0],
        ],
        Matrix::affine_transformation_2d(20.0, Some(center), angle, None),
        8,
    );
    d3dx9_36_matrix_near(
        [
            [10.0, 17.320507, 0.0, 0.0],
            [-17.320507, 10.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-6.0, 7.0, 0.0, 1.0],
        ],
        Matrix::affine_transformation_2d(20.0, None, angle, Some(translation)),
        1,
    );
    d3dx9_36_matrix_near(
        [
            [14.142133, 14.142133, 0.0, 0.0],
            [-14.142133, 14.142133, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        Matrix::affine_transformation_2d(-20.0, None, 5.0 * D3DX_PI / 4.0, None),
        8,
    );
}

/// `D3DXMatrixReflect` and `D3DXMatrixShadow` of Wine's `D3DXMatrixTest` in
/// `dlls/d3dx9_36/tests/math.c`, with the same plane, light and ULP tolerances. Wine's `light.z`
/// is a C `double` literal, so it is rounded from `f64` as the C code does.
fn d3dx9_36_matrix_reflect_shadow() {
    use mpf_d3dx9_36::{Matrix, Plane, Vec4};

    let plane = Plane {
        a: -3.0,
        b: -1.0,
        c: 4.0,
        d: 7.0,
    };
    d3dx9_36_matrix_near(
        [
            [0.30769235, -0.23076922, 0.92307687, 0.0],
            [-0.23076922, 0.92307693, 0.30769232, 0.0],
            [0.92307687, 0.30769232, -0.23076922, 0.0],
            [1.6153846, 0.53846157, -2.1538463, 1.0],
        ],
        Matrix::reflect(plane),
        32,
    );
    let light = Vec4 {
        x: 9.6,
        y: 8.5,
        z: 7.4_f64 as f32,
        w: 6.3,
    };
    d3dx9_36_matrix_near(
        [
            [12.786773, 5.0009613, 4.3537784, 3.7065949],
            [1.8827150, 8.8056154, 1.4512594, 1.2355317],
            [-7.5308599, -6.6679487, 1.3335901, -4.9421268],
            [-13.179006, -11.668910, -10.158816, -1.5100943],
        ],
        Matrix::shadow(light, plane),
        8,
    );
}

/// `D3DXFloat32To16Array` and `D3DXFloat16To32Array` of Wine's `test_D3DXFloat_Array` in
/// `dlls/d3dx9_36/tests/math.c`. The inputs are bit patterns, as in Wine. Encoding accepts either
/// platform result of Wine's table; decoding must give each platform's single output.
fn d3dx9_36_float_arrays() {
    use mpf_d3dx9_36::{float16_to_32_array, float32_to_16_array};

    // (single input bits, half version 1, half version 2, single output version 1, version 2)
    const TABLE: [(u32, u16, u16, u32, u32); 27] = [
        (0x479c4000, 0x7c00, 0x7ce2, 0x47800000, 0x479c4000),
        (0x477fdf00, 0x7bff, 0x7bff, 0x477fe000, 0x477fe000),
        (0x477fe000, 0x7bff, 0x7bff, 0x477fe000, 0x477fe000),
        (0x477ff000, 0x7bff, 0x7c00, 0x477fe000, 0x47800000),
        (0x477ff100, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
        (0x477ffe00, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
        (0x477fff00, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
        (0x47800000, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
        (0xc79c4000, 0xfc00, 0xfce2, 0xc7800000, 0xc79c4000),
        (0xc77fdf00, 0xfbff, 0xfbff, 0xc77fe000, 0xc77fe000),
        (0xc77fe000, 0xfbff, 0xfbff, 0xc77fe000, 0xc77fe000),
        (0xc77ff000, 0xfbff, 0xfc00, 0xc77fe000, 0xc7800000),
        (0xc77ff100, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
        (0xc77ffe00, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
        (0xc77fff00, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
        (0xc7800000, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
        (0x7f800000, 0x7c00, 0x7fff, 0x47800000, 0x47ffe000),
        (0xff800000, 0xffff, 0xffff, 0xc7ffe000, 0xc7ffe000),
        (0x7fc00000, 0x7fff, 0xffff, 0x47ffe000, 0xc7ffe000),
        (0xffc00000, 0xffff, 0xffff, 0xc7ffe000, 0xc7ffe000),
        (0x00000000, 0x0000, 0x0000, 0x00000000, 0x00000000),
        (0x80000000, 0x8000, 0x8000, 0x80000000, 0x80000000),
        (0x330007ff, 0x0000, 0x0000, 0x00000000, 0x00000000),
        (0xb30007ff, 0x8000, 0x8000, 0x80000000, 0x80000000),
        (0x33000800, 0x0001, 0x0000, 0x33800000, 0x00000000),
        (0xb3000800, 0x8001, 0x8000, 0xb3800000, 0x80000000),
        (0x33c00000, 0x0002, 0x0001, 0x34000000, 0x33800000),
    ];
    for (single_in, half_v1, half_v2, single_v1, single_v2) in TABLE {
        let mut half = [0u16];
        float32_to_16_array(&mut half, &[f32::from_bits(single_in)]);
        assert!(
            half[0] == half_v1 || half[0] == half_v2,
            "encoding {single_in:#010x}: expected {half_v1:#06x} or {half_v2:#06x}, got {:#06x}",
            half[0]
        );
        let mut single = [0.0f32];
        float16_to_32_array(&mut single, &[half_v1]);
        assert_eq!(single[0].to_bits(), single_v1, "decoding {half_v1:#06x}");
        float16_to_32_array(&mut single, &[half_v2]);
        assert_eq!(single[0].to_bits(), single_v2, "decoding {half_v2:#06x}");
    }

    // Wine returns 0x7fff for values past the half range; 0xffff is the negative pattern.
    let mut overflow = [0u16; 4];
    float32_to_16_array(&mut overflow, &[1.0e6, -1.0e6, f32::MAX, -f32::MAX]);
    assert_eq!(overflow, [0x7fff, 0xffff, 0x7fff, 0xffff]);
}

/// `D3DXPlaneTransformArray` of Wine's `test_D3DXVec_Array` in `dlls/d3dx9_36/tests/math.c`.
fn d3dx9_36_plane_transform_array() {
    use mpf_d3dx9_36::plane_transform_array;

    let input = d3dx9_36_vec_array_input();
    let mut out = [0u8; 112];
    plane_transform_array(&mut out[16..], 16, &input, 16, d3dx9_36_vec3_matrix(), 5);
    d3dx9_36_vec_array_near(
        &out,
        &[
            [90.0, 100.0, 110.0, 120.0],
            [82.0, 92.0, 102.0, 112.0],
            [74.0, 84.0, 94.0, 104.0],
            [66.0, 76.0, 86.0, 96.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        0,
    );
}

/// `D3DXFresnelTerm` through the d3dx9_32 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_32_fresnel() {
    let fresnel = mpf_d3dx9_32::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_33 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_33_fresnel() {
    let fresnel = mpf_d3dx9_33::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_34 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_34_fresnel() {
    let fresnel = mpf_d3dx9_34::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_35 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_35_fresnel() {
    let fresnel = mpf_d3dx9_35::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// All seeded cases.
pub fn all() -> Vec<Case> {
    vec![
        Case {
            name: "prntvpt!PTOpenProvider/PTOpenProviderEx version negotiation",
            run: prntvpt_provider_version_negotiation,
        },
        Case {
            name: "shlwapi!PathFindFileName/Extension/IsRelative/UNC/SkipRoot/RemoveFileSpecW",
            run: shlwapi_path_helpers,
        },
        Case {
            name:
                "shlwapi!StrChr/StrStr/StrCpy/StrCat/StrNCat/StrCpyNX/StrCatChain/SHStripMneumonicW",
            run: shlwapi_string_helpers,
        },
        Case {
            name: "shlwapi!SHSearchMapInt/SHStringFromGUIDW/GUIDFromStringW",
            run: shlwapi_guid_and_map,
        },
        Case {
            name: "kernelbase!PathCchStripPrefix",
            run: kernelbase_strip_prefix,
        },
        Case {
            name: "msvcrt!wcscmp/wcslen/_wcsicmp",
            run: msvcrt_wide_compare,
        },
        Case {
            name: "oleaut32!VarI1From*/VarUI1From* range checks",
            run: oleaut32_narrowing,
        },
        Case {
            name: "rpcrt4!UuidFromString/UuidToString roundtrip",
            run: rpcrt4_uuid_string_roundtrip,
        },
        Case {
            name: "rpcrt4!UuidEqual grid",
            run: rpcrt4_uuid_equal_grid,
        },
        Case {
            name: "ole32!CoGetState/CoSetState thread-local state",
            run: ole32_thread_com_state,
        },
        Case {
            name: "ole32!CLSIDFromString/IIDFromString/StringFromGUID2",
            run: ole32_guid_strings,
        },
        Case {
            name: "shell32!ILGetSize/ILGetNext/ILFindLastID PIDL layout",
            run: shell32_pidl_layout,
        },
        Case {
            name: "ucrtbase!_initialize/_register/_execute_onexit_table",
            run: ucrtbase_onexit_table,
        },
        Case {
            name: "ucrtbase!__isascii/__toascii/__iscsym/__iscsymf",
            run: ucrtbase_ctype_predicates,
        },
        Case {
            name: "kernel32!lstrlenW semantics",
            run: kernel32_lstrlen_semantics,
        },
        Case {
            name: "kernel32!lstrcpynW truncation",
            run: kernel32_lstrcpyn_truncation,
        },
        Case {
            name: "ntdll!RtlCompareUnicodeString/Equal",
            run: ntdll_rtl_compare,
        },
        Case {
            name: "ntdll!ANSI<->Unicode roundtrip",
            run: ntdll_ansi_roundtrip,
        },
        Case {
            name: "ntdll!RtlAllocateHeap/RtlFreeHeap",
            run: ntdll_heap,
        },
        Case {
            name: "ntdll!critical section recursion",
            run: ntdll_critical_section,
        },
        Case {
            name: "ntdll!object handle table",
            run: ntdll_object_handles,
        },
        Case {
            name: "ntdll!runtime event duplicates/rights (host-only)",
            run: ntdll_runtime_event_duplicates_and_rights,
        },
        Case {
            name: "ntdll!runtime semaphore acquire/release (host-only)",
            run: ntdll_runtime_semaphore_acquire_release,
        },
        Case {
            name: "ntdll!runtime atomic multiwait (host-only)",
            run: ntdll_runtime_atomic_multiwait,
        },
        Case {
            name: "ntdll!runtime cross-thread wake (host-only)",
            run: ntdll_runtime_cross_thread_wake,
        },
        Case {
            name: "ntdll!exception guard catches panic",
            run: ntdll_exception_guard,
        },
        Case {
            name: "pe!parse headers",
            run: pe_parse_headers,
        },
        Case {
            name: "pe!exports/imports/relocs/TLS/delay",
            run: pe_tables,
        },
        Case {
            name: "pe!parse_mapped export lookup",
            run: pe_mapped,
        },
        Case {
            name: "loader!map/relocate/resolve",
            run: loader_pipeline,
        },
        Case {
            name: "winnt!PEB/TEB x64 offsets",
            run: winnt_layouts,
        },
        Case {
            name: "wineboot!prefix + hives",
            run: wineboot_prefix,
        },
        Case {
            name: "advapi32!Reg* roundtrip",
            run: advapi32_registry,
        },
        Case {
            name: "kernel32!CreateFileW/ReadFile/WriteFile",
            run: kernel32_file,
        },
        Case {
            name: "kernel32!GetModuleHandle/GetProcAddress",
            run: kernel32_module,
        },
        Case {
            name: "kernel32!CreateThread/WaitForSingleObject",
            run: kernel32_thread,
        },
        Case {
            name: "kernel32!GetCurrentProcess(Id)",
            run: kernel32_process,
        },
        Case {
            name: "shfolder!SHGetFolderPathA/W forwarders",
            run: shfolder_forwarders,
        },
        Case {
            name: "d3d8thk!stub export records",
            run: d3d8thk_stub_exports,
        },
        Case {
            name: "profapi!ordinal-only stub exports",
            run: profapi_ordinal_stubs,
        },
        Case {
            name: "sfc_os!stub and fixed-return exports",
            run: sfc_os_exports,
        },
        Case {
            name: "rasdlg!dialog and stub exports",
            run: rasdlg_exports,
        },
        Case {
            name: "cryptxml!stub export records",
            run: cryptxml_stub_exports,
        },
        Case {
            name: "dataexchange!oracle output matches",
            run: dataexchange_oracle_output,
        },
        Case {
            name: "d3dx9_36!D3DXColor*/D3DXFresnelTerm",
            run: d3dx9_36_color_and_fresnel,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixLookAtLH/RH",
            run: d3dx9_36_matrix_look_at,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixOrtho*/PerspectiveFov/Perspective*",
            run: d3dx9_36_matrix_projection,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixRotationAxis/Quaternion/YawPitchRoll",
            run: d3dx9_36_matrix_rotation,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixTransformation",
            run: d3dx9_36_matrix_transformation,
        },
        Case {
            name: "d3dx9_36!test_Matrix_Transformation2D/D3DXMatrixTransformation2D",
            run: d3dx9_36_matrix_transformation_2d,
        },
        Case {
            name: "d3dx9_36!test_Matrix_Decompose/D3DXMatrixDecompose",
            run: d3dx9_36_matrix_decompose,
        },
        Case {
            name: "d3dx9_36!test_matrix_stack/ID3DXMatrixStack",
            run: d3dx9_36_matrix_stack,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3Add,Scale,Lerp,Maximize,Minimize,LengthSq",
            run: d3dx9_36_vec3_scalar,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3Cross,Dot,Length,Normalize,Subtract",
            run: d3dx9_36_vec3_cross_dot_length_normalize_subtract,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3BaryCentric,CatmullRom,Hermite",
            run: d3dx9_36_vec3_interpolation,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3Transform,TransformCoord,TransformNormal",
            run: d3dx9_36_vec3_transform,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3Project",
            run: d3dx9_36_vec3_project,
        },
        Case {
            name: "d3dx9_36!D3DXVector3Test/D3DXVec3Unproject",
            run: d3dx9_36_vec3_unproject,
        },
        Case {
            name: "d3dx9_36!test_D3DXVec_Array/D3DXVec2TransformArray,D3DXVec2TransformCoordArray,D3DXVec2TransformNormalArray,D3DXVec3ProjectArray,D3DXVec3TransformArray,D3DXVec3TransformCoordArray,D3DXVec3TransformNormalArray,D3DXVec3UnprojectArray,D3DXVec4TransformArray",
            run: d3dx9_36_vec_arrays,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixAffineTransformation",
            run: d3dx9_36_affine_transformation,
        },
        Case {
            name: "d3dx9_36!test_Matrix_AffineTransformation2D/D3DXMatrixAffineTransformation2D",
            run: d3dx9_36_affine_transformation_2d,
        },
        Case {
            name: "d3dx9_36!D3DXMatrixTest/D3DXMatrixReflect,D3DXMatrixShadow",
            run: d3dx9_36_matrix_reflect_shadow,
        },
        Case {
            name: "d3dx9_36!test_D3DXFloat_Array/D3DXFloat32To16Array,D3DXFloat16To32Array",
            run: d3dx9_36_float_arrays,
        },
        Case {
            name: "d3dx9_36!test_D3DXVec_Array/D3DXPlaneTransformArray",
            run: d3dx9_36_plane_transform_array,
        },
        Case {
            name: "d3dx9_37!D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_37_fresnel_alias,
        },
        Case {
            name: "d3dx9_38!D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_38_fresnel_alias,
        },
        Case {
            name: "d3dx9_39!D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_39_fresnel_alias,
        },
        Case {
            name: "d3dx9_40!D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_40_fresnel_alias,
        },
        Case {
            name: "d3dx9_41!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_41_color_and_fresnel,
        },
        Case {
            name: "d3dx9_42!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_42_color_and_fresnel,
        },
        Case {
            name: "d3dx9_43!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_43_color_and_fresnel,
        },
        Case {
            name: "d3dx9_24!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_24_color_and_fresnel,
        },
        Case {
            name: "d3dx9_25!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_25_color_and_fresnel,
        },
        Case {
            name: "d3dx9_26!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_26_color_and_fresnel,
        },
        Case {
            name: "d3dx9_27!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_27_color_and_fresnel,
        },
        Case {
            name: "d3dx9_28!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_28_color_and_fresnel,
        },
        Case {
            name: "d3dx9_29!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_29_color_and_fresnel,
        },
        Case {
            name: "d3dx9_30!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_30_color_and_fresnel,
        },
        Case {
            name: "d3dx9_31!D3DXColor*/D3DXFresnelTerm (alias of d3dx9_36)",
            run: d3dx9_31_color_and_fresnel,
        },
        Case {
            name: "d3dx9_32!D3DXColor*/D3DXFresnelTerm",
            run: d3dx9_32_fresnel,
        },
        Case {
            name: "d3dx9_33!D3DXColor*/D3DXFresnelTerm",
            run: d3dx9_33_fresnel,
        },
        Case {
            name: "d3dx9_34!D3DXColor*/D3DXFresnelTerm",
            run: d3dx9_34_fresnel,
        },
        Case {
            name: "d3dx9_35!D3DXColor*/D3DXFresnelTerm",
            run: d3dx9_35_fresnel,
        },
        Case {
            name: "dinput8!keyboard/map_dik_code (alias of dinput)",
            run: dinput8_map_dik_code_alias,
        },
        Case {
            name: "comctl32_v6!test_dpa/DPA_Create/DPA_InsertPtr/DPA_GetPtr (alias of comctl32)",
            run: comctl32_v6_dpa_alias,
        },
        Case {
            name: "mfasfsrcsnk!media_source/GetSlowestRate/GetFastestRate/IsRateSupported (alias of mfsrcsnk)",
            run: mfasfsrcsnk_rate_alias,
        },
        Case {
            name: "mfmp4srcsnk!media_source/GetSlowestRate/GetFastestRate/IsRateSupported (alias of mfsrcsnk)",
            run: mfmp4srcsnk_rate_alias,
        },
        Case {
            name: "vcomp90!test_atomic_integer32/_vcomp_atomic_add_i4 (alias of vcomp)",
            run: vcomp90_atomic_add_i4_alias,
        },
        Case {
            name: "vcomp100!test_reduction_integer8/_vcomp_reduction_u1 (alias of vcomp)",
            run: vcomp100_reduction_u1_alias,
        },
        Case {
            name: "vcomp110!test_reduction_integer8/_vcomp_reduction_u1 (alias of vcomp)",
            run: vcomp110_reduction_u1_alias,
        },
        Case {
            name: "vcomp120!test_atomic_integer32/_vcomp_atomic_add_i4 (alias of vcomp)",
            run: vcomp120_atomic_add_i4_alias,
        },
        Case {
            name: "vcomp140!test_atomic_integer32/_vcomp_atomic_add_i4 (alias of vcomp)",
            run: vcomp140_atomic_add_i4_alias,
        },
        Case {
            name: "msvcr100!test_strcmp/strcmp (alias of msvcrt)",
            run: msvcr100_strcmp_alias,
        },
        Case {
            name: "msvcr110!test__stricmp/_stricmp (alias of msvcrt)",
            run: msvcr110_stricmp_alias,
        },
        Case {
            name: "msvcr120!test_wcscmp/wcscmp (alias of msvcrt)",
            run: msvcr120_wcscmp_alias,
        },
        Case {
            name: "msvcr120_app!test_tolower/tolower (alias of msvcrt)",
            run: msvcr120_app_tolower_alias,
        },
        Case {
            name: "msvcrtd!test__stricmp/_strcmpi (alias of msvcrt)",
            run: msvcrtd_strcmpi_alias,
        },
        Case {
            name: "msvcrt20!test_atoi/atoi (alias of msvcrt)",
            run: msvcrt20_atoi_alias,
        },
        Case {
            name: "msvcrt40!test_atoi/atoi (alias of msvcrt)",
            run: msvcrt40_atoi_forward_alias,
        },
    ]
}

/// `map_dik_code` through the dinput8 alias crate, which re-exports the dinput port. A version
/// 0x0700 keyboard with a zero scan code takes the VK-to-scan value, here 0x1e.
fn dinput8_map_dik_code_alias() {
    assert_eq!(mpf_dinput8::map_dik_code(0, 0, 0x0700, 0x1e), 0x1e);
}

/// DPA create, insert and lookup through the comctl32_v6 alias, which re-exports the comctl32
/// `dpa.c` port that Wine's `test_dpa` exercises.
fn comctl32_v6_dpa_alias() {
    let mut dpa =
        mpf_comctl32_v6::dpa_create(8, &mut |_| true).expect("DPA header allocation succeeds");
    let index = mpf_comctl32_v6::dpa_insert_ptr(Some(dpa.as_mut()), 0, 0x10, &mut |_| true);
    assert_eq!(index, 0, "inserting at the end returns the index");
    assert_eq!(mpf_comctl32_v6::dpa_get_ptr(Some(&dpa), 0), 0x10);
}

/// The shared `mfsrcsnk` rate checks through the mfasfsrcsnk alias, which re-exports the
/// `mpf-mfsrcsnk` rate module. The values are the ones that module's oracle checks.
fn mfasfsrcsnk_rate_alias() {
    use mpf_mfasfsrcsnk::rate::{
        fastest_rate, is_rate_supported, set_rate, slowest_rate, RateDirection,
    };
    assert_eq!(slowest_rate().to_bits(), 0);
    assert_eq!(fastest_rate(RateDirection::Forward).to_bits(), 0x4974_2400);
    assert_eq!(fastest_rate(RateDirection::Reverse).to_bits(), 0xC974_2400);
    assert_eq!(is_rate_supported(1_000_001.0), (0xC00D_36D0, 1_000_001.0));
    assert_eq!(set_rate(-1.0), Err(0xC00D_36D2));
}

/// The shared `mfsrcsnk` rate checks through the mfmp4srcsnk alias, which re-exports the
/// `mpf-mfsrcsnk` rate module. The values are the ones that module's oracle checks.
fn mfmp4srcsnk_rate_alias() {
    use mpf_mfmp4srcsnk::rate::{
        fastest_rate, is_rate_supported, set_rate, slowest_rate, RateDirection,
    };
    assert_eq!(slowest_rate().to_bits(), 0);
    assert_eq!(fastest_rate(RateDirection::Forward).to_bits(), 0x4974_2400);
    assert_eq!(fastest_rate(RateDirection::Reverse).to_bits(), 0xC974_2400);
    assert_eq!(is_rate_supported(1_000_001.0), (0xC00D_36D0, 1_000_001.0));
    assert_eq!(set_rate(-1.0), Err(0xC00D_36D2));
}

/// `D3DXFresnelTerm` through the d3dx9_37 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_37_fresnel_alias() {
    let fresnel = mpf_d3dx9_37::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_38 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_38_fresnel_alias() {
    let fresnel = mpf_d3dx9_38::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_39 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_39_fresnel_alias() {
    let fresnel = mpf_d3dx9_39::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXFresnelTerm` through the d3dx9_40 alias crate, which re-exports the d3dx9_36 port.
/// The expectation is the one `d3dx9_36_color_and_fresnel` checks.
fn d3dx9_40_fresnel_alias() {
    let fresnel = mpf_d3dx9_40::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_41 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_41_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_41::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_41::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_42 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_42_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_42::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_42::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_43 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_43_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_43::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_43::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_24 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_24_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_24::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_24::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_25 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_25_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_25::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_25::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_26 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_26_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_26::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_26::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_27 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_27_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_27::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_27::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_28 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_28_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_28::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_28::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_29 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_29_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_29::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_29::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_30 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_30_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_30::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_30::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `D3DXCOLOR` DWORD round trip and `D3DXFresnelTerm` through the d3dx9_31 alias crate, which
/// re-exports the d3dx9_36 port. The expectations are the ones `d3dx9_36_color_and_fresnel`
/// checks.
fn d3dx9_31_color_and_fresnel() {
    assert_eq!(
        mpf_d3dx9_31::Color::from_argb(0x1234_5678).to_argb(),
        0x1234_5678
    );
    let fresnel = mpf_d3dx9_31::fresnel_term(0.5, 1.5);
    assert!(fresnel.to_bits().abs_diff(8.918_671_28e-2f32.to_bits()) <= 1);
}

/// `_vcomp_atomic_add_i4` through the vcomp90 forwarder crate, which re-exports the vcomp port.
/// The row is `test_atomic_integer32` in `dlls/vcomp/tests/vcomp.c`.
fn vcomp90_atomic_add_i4_alias() {
    assert_eq!(
        mpf_vcomp90::atomic::add_i4(0x11223344, 0x77665544),
        -0x77777778
    );
}

/// `_vcomp_reduction_u1` through the vcomp100 crate, built from `dlls/vcomp`. The spec makes it
/// an alias of `_vcomp_reduction_i1`, so the same combine runs. The row is the ADD case of
/// `test_reduction_integer8`.
fn vcomp100_reduction_u1_alias() {
    assert_eq!(
        mpf_vcomp100::reduction::combine_i8(0x100, 0x11, 0x77),
        -0x78
    );
}

/// `_vcomp_reduction_u1` through the vcomp110 spec table: the alias resolves to
/// `_vcomp_reduction_i1`, and the combine of that export gives the ADD row of
/// `test_reduction_integer8`.
fn vcomp110_reduction_u1_alias() {
    let export = mpf_vcomp110::resolve_export("_vcomp_reduction_u1");
    assert_eq!(export.map(|e| e.name), Some("_vcomp_reduction_i1"));
    assert_eq!(
        mpf_vcomp110::reduction::combine_i8(0x100, 0x11, 0x77),
        -0x78
    );
}

/// `_vcomp_atomic_add_i4` through the vcomp120 crate, which re-exports the vcomp port.
fn vcomp120_atomic_add_i4_alias() {
    assert_eq!(
        mpf_vcomp120::atomic::add_i4(0x11223344, 0x77665544),
        -0x77777778
    );
}

/// `_vcomp_atomic_add_i4` through the vcomp140 crate, which re-exports the vcomp port.
fn vcomp140_atomic_add_i4_alias() {
    assert_eq!(
        mpf_vcomp140::atomic::add_i4(0x11223344, 0x77665544),
        -0x77777778
    );
}

/// `strcmp` through the msvcr100 alias crate, which re-exports the msvcrt port. msvcr100 builds
/// from msvcrt's sources, so Wine's `test_strcmp` in `dlls/msvcrt/tests/string.c` covers it.
fn msvcr100_strcmp_alias() {
    assert_eq!(
        mpf_msvcr100::strcmp(b"abc", b"abd"),
        mpf_msvcrt::strcmp(b"abc", b"abd")
    );
    assert!(mpf_msvcr100::strcmp(b"abc", b"abd") < 0);
}

/// `_stricmp` through the msvcr110 alias crate, which re-exports the msvcrt port. Wine's
/// `test__stricmp` in `dlls/msvcrt/tests/string.c` covers the shared source.
fn msvcr110_stricmp_alias() {
    assert_eq!(
        mpf_msvcr110::_stricmp(b"ABC", b"abc"),
        mpf_msvcrt::stricmp(b"ABC", b"abc")
    );
}

/// `wcscmp` through the msvcr120 alias crate, which re-exports the msvcrt port. Wine's
/// `test_wcscmp` in `dlls/msvcrt/tests/string.c` covers the shared source.
fn msvcr120_wcscmp_alias() {
    assert_eq!(
        mpf_msvcr120::wcscmp(&w("a"), &w("z")),
        mpf_msvcrt::wcscmp(&w("a"), &w("z"))
    );
    assert_eq!(mpf_msvcr120::wcscmp(&w("a"), &w("z")).signum(), -1);
}

/// `tolower` through the msvcr120_app alias crate, which forwards to the msvcr120 re-export of the
/// msvcrt port. msvcr120_app has no Wine tests, so the case uses `test_tolower` from msvcrt's
/// `dlls/msvcrt/tests/string.c`.
fn msvcr120_app_tolower_alias() {
    assert_eq!(
        mpf_msvcr120_app::tolower(0x41),
        mpf_msvcrt::ctype::tolower(0x41)
    );
    assert_eq!(mpf_msvcr120_app::tolower(0x41), 0x61);
}

/// `_strcmpi` through the msvcrtd alias crate, which re-exports the msvcrt `stricmp` port. Wine's
/// `test__stricmp` in `dlls/msvcrt/tests/string.c` covers the shared source that msvcrtd builds from.
fn msvcrtd_strcmpi_alias() {
    assert_eq!(
        mpf_msvcrtd::_strcmpi(b"ABC", b"abc"),
        mpf_msvcrt::stricmp(b"ABC", b"abc")
    );
}

/// `atoi` through the msvcrt20 alias crate, which re-exports the msvcrt port. Wine's `test_atoi`
/// in `dlls/msvcrt/tests/string.c` expects `0` for `"4294967296"`: msvcrt.dll wraps the overflow.
fn msvcrt20_atoi_alias() {
    assert_eq!(mpf_msvcrt20::atoi(b"-1"), mpf_msvcrt::atoi(b"-1"));
    assert_eq!(mpf_msvcrt20::atoi(b"-1"), -1);
    assert_eq!(
        mpf_msvcrt20::atoi(b"4294967296"),
        mpf_msvcrt::atoi(b"4294967296")
    );
    assert_eq!(mpf_msvcrt20::atoi(b"4294967296"), 0);
}

/// `atoi` through the msvcrt40 alias crate: the export table forwards `atoi` to `msvcrt`, and the
/// re-export resolves to the `mpf-msvcrt` port, which gives Wine's `test_atoi` results.
fn msvcrt40_atoi_forward_alias() {
    let forward = mpf_msvcrt40::forward("atoi").map(|target| (target.module, target.function));
    assert_eq!(forward, Some(("msvcrt", "atoi")));
    assert_eq!(mpf_msvcrt40::atoi(b"-1"), mpf_msvcrt::atoi(b"-1"));
    assert_eq!(mpf_msvcrt40::atoi(b"-1"), -1);
    assert_eq!(
        mpf_msvcrt40::atoi(b"4294967296"),
        mpf_msvcrt::atoi(b"4294967296")
    );
    assert_eq!(mpf_msvcrt40::atoi(b"4294967296"), 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cases_pass() {
        let cases = all();
        let (passed, failed) = crate::run(&cases);
        assert_eq!(failed, 0, "conformance failures");
        assert_eq!(passed, cases.len());
    }
}
