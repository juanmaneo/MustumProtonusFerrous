//! Expectations read from Wine's `dlls/appwiz.cpl` (`addons.c`, `appwiz.c`, `res.h`, `appwiz.rc`)
//! and the Win32 values in Wine's `include/` headers. None of them were recorded from a Wine run.
//! The Wine tree has no `dlls/appwiz.cpl/tests` directory to take them from.

use mpf_appwiz_cpl::{
    cache_file_path, cache_file_path_ensured, complete_download, cpl_getcount, cpl_inquire,
    install_file, install_from_cache, install_from_file, keep_first_file_name,
    registered_package_dir, stop_outcome, winebrowser_command_line, Addon, AddonMessage,
    CacheError, CplInfo, DownloadProgress, InstallRes, StopOutcome, E_ABORT, E_FAIL,
    REINSTALL_PROPERTIES,
};
use std::cell::{Cell, RefCell};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn wides(list: &[&str]) -> Vec<Vec<u16>> {
    list.iter().map(|text| wide(text)).collect()
}

type MsiCall = (Vec<u16>, Option<String>);

/// Runs `install_file` with an `msi` stub that answers `answers` in order and records each call.
fn run_install_file(file: &[u16], answers: &[u32]) -> (InstallRes, Vec<MsiCall>) {
    let calls = RefCell::new(Vec::new());
    let mut answers = answers.iter().copied();
    let res = install_file(file, |name, props| {
        calls
            .borrow_mut()
            .push((name.to_vec(), props.map(str::to_string)));
        answers.next().unwrap_or(0)
    });
    (res, calls.into_inner())
}

#[test]
fn addon_config_keys_and_dialog_ids_come_from_addons_info() {
    assert_eq!(Addon::Gecko.config_key(), "MSHTML");
    assert_eq!(Addon::Gecko.url_config_key(), "GeckoUrl");
    assert_eq!(Addon::Gecko.dir_config_key(), "GeckoCabDir");
    assert_eq!(Addon::Gecko.dialog_id(), 1200);
    assert_eq!(Addon::Mono.config_key(), "Dotnet");
    assert_eq!(Addon::Mono.url_config_key(), "MonoUrl");
    assert_eq!(Addon::Mono.dir_config_key(), "MonoCabDir");
    assert_eq!(Addon::Mono.dialog_id(), 1204);
}

#[test]
fn install_file_retries_with_reinstall_properties_only_after_product_version() {
    let file = wide("C:\\a.msi");
    assert_eq!(REINSTALL_PROPERTIES, "REINSTALL=ALL REINSTALLMODE=vomus");

    let (res, calls) = run_install_file(&file, &[0]);
    assert_eq!(res, InstallRes::Ok);
    assert_eq!(calls, vec![(file.clone(), None)]);

    let (res, calls) = run_install_file(&file, &[1638, 0]);
    assert_eq!(res, InstallRes::Ok);
    assert_eq!(
        calls,
        vec![
            (file.clone(), None),
            (file.clone(), Some(REINSTALL_PROPERTIES.to_string())),
        ]
    );

    let (res, calls) = run_install_file(&file, &[5]);
    assert_eq!(res, InstallRes::Failed);
    assert_eq!(calls.len(), 1);

    let (res, calls) = run_install_file(&file, &[1638, 1603]);
    assert_eq!(res, InstallRes::Failed);
    assert_eq!(calls.len(), 2);
}

#[test]
fn install_from_file_canonicalizes_opens_then_installs_the_drive_path() {
    let log = RefCell::new(Vec::<String>::new());
    let res = install_from_file(
        &wide("\\??\\C:\\wine"),
        &wide("share"),
        &wide("f.msi"),
        |path| {
            log.borrow_mut()
                .push(format!("canonicalize {}", String::from_utf16_lossy(path)));
            Some(path.to_vec())
        },
        |canonical| {
            log.borrow_mut()
                .push(format!("open {}", String::from_utf16_lossy(canonical)));
            Some(wide("\\\\?\\C:\\wine\\share\\f.msi"))
        },
        |name, props| {
            log.borrow_mut()
                .push(format!("msi {} {props:?}", String::from_utf16_lossy(name)));
            0
        },
    );
    assert_eq!(res, InstallRes::Ok);
    assert_eq!(
        log.into_inner(),
        [
            "canonicalize \\\\?\\C:\\wine\\share\\f.msi",
            "open \\\\?\\C:\\wine\\share\\f.msi",
            "msi C:\\wine\\share\\f.msi None",
        ]
    );
}

#[test]
fn install_from_file_gives_next_unless_canonicalize_open_and_length_all_succeed() {
    let dir = wide("C:\\w");
    let file = wide("f.msi");
    let installs = Cell::new(0);
    let msi = |_: &[u16], _: Option<&str>| {
        installs.set(installs.get() + 1);
        0
    };
    let opens = Cell::new(0);
    let res = install_from_file(
        &dir,
        &wide(""),
        &file,
        |_| None,
        |_| {
            opens.set(opens.get() + 1);
            None
        },
        msi,
    );
    assert_eq!(res, InstallRes::Next);
    assert_eq!(opens.get(), 0);

    let res = install_from_file(
        &dir,
        &wide(""),
        &file,
        |path| Some(path.to_vec()),
        |_| None,
        msi,
    );
    assert_eq!(res, InstallRes::Next);

    let res = install_from_file(
        &dir,
        &wide(""),
        &file,
        |path| Some(path.to_vec()),
        |_| Some(wide("\\\\?\\C:")),
        msi,
    );
    assert_eq!(res, InstallRes::Next);
    assert_eq!(installs.get(), 0);

    let res = install_from_file(
        &dir,
        &wide(""),
        &file,
        |path| Some(path.to_vec()),
        |_| Some(wide("\\\\?\\C:\\f")),
        msi,
    );
    assert_eq!(res, InstallRes::Ok);
    assert_eq!(installs.get(), 1);
}

#[test]
fn registered_package_dir_preserves_the_prefix_terminator_in_wine() {
    assert_eq!(
        registered_package_dir(&wide("/opt/x")),
        wide("\\\\?\\unix\0/opt/x")
    );
    let mut value = wide("/a");
    value.extend([0, u16::from(b'z')]);
    assert_eq!(registered_package_dir(&value), wide("\\\\?\\unix\0/a"));
    assert_eq!(registered_package_dir(&wide("")), wide("\\\\?\\unix\0"));
}

#[test]
fn registered_package_dir_installs_with_an_empty_subdirectory() {
    let dir = registered_package_dir(&wide("/opt/x"));
    let seen = RefCell::new(Vec::new());
    let res = install_from_file(
        &dir,
        &wide(""),
        &wide("wine-mono-11.3.0-x86.msi"),
        |path| {
            seen.borrow_mut().push(path.to_vec());
            None
        },
        |_| None,
        |_, _| 0,
    );
    assert_eq!(res, InstallRes::Next);
    assert_eq!(
        seen.into_inner(),
        vec![wide("\\\\?\\unix\\\\wine-mono-11.3.0-x86.msi")]
    );
}

#[test]
fn cache_file_path_ensured_creates_the_cache_then_wine_directory() {
    let created = RefCell::new(Vec::new());
    let path = cache_file_path_ensured(Some(&wide("/x")), None, &wide("f.msi"), |dir| {
        created.borrow_mut().push(dir.to_vec());
        Ok(())
    });
    assert_eq!(path, Ok(wide("\\\\?\\unix/x\\wine\\f.msi")));
    assert_eq!(
        created.into_inner(),
        wides(&["\\\\?\\unix/x", "\\\\?\\unix/x\\wine"])
    );
}

#[test]
fn cache_file_path_ensured_treats_already_exists_as_success_and_stops_at_other_errors() {
    let exists = cache_file_path_ensured(Some(&wide("/x")), None, &wide("f.msi"), |_| Err(183));
    assert_eq!(exists, Ok(wide("\\\\?\\unix/x\\wine\\f.msi")));

    let calls = Cell::new(0);
    let failed_on_wine = cache_file_path_ensured(Some(&wide("/x")), None, &wide("f.msi"), |_| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            Ok(())
        } else {
            Err(5)
        }
    });
    assert_eq!(
        failed_on_wine,
        Err(CacheError::CreateDirectory {
            path: wide("\\\\?\\unix/x\\wine"),
            code: 5,
        })
    );
    assert_eq!(calls.get(), 2);

    let calls = Cell::new(0);
    let failed_on_cache = cache_file_path_ensured(Some(&wide("/x")), None, &wide("f.msi"), |_| {
        calls.set(calls.get() + 1);
        Err(5)
    });
    assert_eq!(
        failed_on_cache,
        Err(CacheError::CreateDirectory {
            path: wide("\\\\?\\unix/x"),
            code: 5,
        })
    );
    assert_eq!(calls.get(), 1);
}

#[test]
fn cache_file_path_ensured_needs_a_location_before_creating_anything() {
    let calls = Cell::new(0);
    let res = cache_file_path_ensured(None, None, &wide("f"), |_| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    assert_eq!(res, Err(CacheError::NoLocation));
    assert_eq!(calls.get(), 0);

    assert_eq!(
        cache_file_path_ensured(Some(&wide("")), None, &wide("f"), |_| Ok(())),
        Err(CacheError::NoLocation)
    );
    assert_eq!(
        cache_file_path_ensured(
            Some(&wide("")),
            Some(&wide("\\\\h")),
            &wide("f"),
            |_| Ok(())
        ),
        Ok(wide("\\\\h\\.cache\\wine\\f"))
    );
    assert_eq!(
        cache_file_path_ensured(Some(&wide("/x")), None, &wide("f"), |_| Ok(())).ok(),
        cache_file_path(Some(&wide("/x")), None, &wide("f"))
    );
}

#[test]
fn cache_error_display_names_the_failed_path() {
    let err = CacheError::CreateDirectory {
        path: wide("\\\\?\\unix/x"),
        code: 5,
    };
    assert!(err.to_string().contains("\\\\?\\unix/x"));
    assert!(!CacheError::NoLocation.to_string().is_empty());
}

#[test]
fn install_from_cache_deletes_a_bad_copy_and_installs_a_good_one() {
    let path = wide("C:\\cache\\wine\\f.msi");
    let checks = Cell::new(0);
    let res = install_from_cache(
        None,
        |_| {
            checks.set(checks.get() + 1);
            true
        },
        |_| {},
        |_, _| 0,
    );
    assert_eq!(res, InstallRes::Next);
    assert_eq!(checks.get(), 0);

    let deleted = RefCell::new(Vec::new());
    let res = install_from_cache(
        Some(&path),
        |_| false,
        |deleted_path| deleted.borrow_mut().push(deleted_path.to_vec()),
        |_, _| 0,
    );
    assert_eq!(res, InstallRes::Next);
    assert_eq!(*deleted.borrow(), vec![path.clone()]);

    let installed = RefCell::new(Vec::new());
    let res = install_from_cache(
        Some(&path),
        |_| true,
        |_| {},
        |name, props| {
            installed
                .borrow_mut()
                .push((name.to_vec(), props.map(str::to_string)));
            0
        },
    );
    assert_eq!(res, InstallRes::Ok);
    assert_eq!(*installed.borrow(), vec![(path.clone(), None)]);

    let res = install_from_cache(Some(&path), |_| true, |_| {}, |_, _| 5);
    assert_eq!(res, InstallRes::Failed);
}

#[test]
fn hresult_constants_are_the_win32_values() {
    assert_eq!(E_ABORT as u32, 0x8000_4004);
    assert_eq!(E_FAIL as u32, 0x8000_4005);
}

#[test]
fn stop_outcome_follows_on_stop_binding() {
    let file = wide("C:\\dl\\x.msi");
    let checks = Cell::new(0);
    let check = |_: &[u16]| {
        checks.set(checks.get() + 1);
        true
    };

    assert_eq!(
        stop_outcome(E_ABORT, Some(&file), check),
        StopOutcome::Aborted
    );
    assert_eq!(
        stop_outcome(E_FAIL, Some(&file), check),
        StopOutcome::DownloadFailed
    );
    assert_eq!(
        stop_outcome(E_FAIL, None, check),
        StopOutcome::DownloadFailed
    );
    assert_eq!(stop_outcome(0, None, check), StopOutcome::MissingFile);
    assert_eq!(
        stop_outcome(0, Some(&file), |_| false),
        StopOutcome::InvalidChecksum
    );
    assert_eq!(checks.get(), 0);

    assert_eq!(stop_outcome(0, Some(&file), check), StopOutcome::Install);
    assert_eq!(stop_outcome(1, Some(&file), check), StopOutcome::Install);
    assert_eq!(checks.get(), 2);
}

#[test]
fn stop_outcome_hresult_and_message_match_the_callback() {
    assert_eq!(StopOutcome::MissingFile.hresult(), E_FAIL);
    for outcome in [
        StopOutcome::Aborted,
        StopOutcome::DownloadFailed,
        StopOutcome::InvalidChecksum,
        StopOutcome::Install,
    ] {
        assert_eq!(outcome.hresult(), 0);
    }

    assert_eq!(StopOutcome::Aborted.message(), None);
    assert_eq!(
        StopOutcome::DownloadFailed.message(),
        Some(AddonMessage::DownloadFailed)
    );
    assert_eq!(
        StopOutcome::MissingFile.message(),
        Some(AddonMessage::DownloadFailed)
    );
    assert_eq!(
        StopOutcome::InvalidChecksum.message(),
        Some(AddonMessage::InvalidChecksum)
    );
    assert_eq!(StopOutcome::Install.message(), None);
}

#[test]
fn keep_first_file_name_keeps_the_first_name_up_to_nul() {
    let mut msi_file = None;
    keep_first_file_name(&mut msi_file, &wide("C:\\a.msi"));
    keep_first_file_name(&mut msi_file, &wide("C:\\b.msi"));
    assert_eq!(msi_file, Some(wide("C:\\a.msi")));

    let mut name = wide("C:\\c.msi");
    name.extend([0, u16::from(b'x')]);
    let mut other = None;
    keep_first_file_name(&mut other, &name);
    assert_eq!(other, Some(wide("C:\\c.msi")));
}

#[test]
fn addon_messages_are_the_appwiz_rc_strings() {
    let cases = [
        (AddonMessage::Downloading, 14, "Downloading..."),
        (AddonMessage::Installing, 15, "Installing..."),
        (
            AddonMessage::InvalidChecksum,
            16,
            "Unexpected checksum of downloaded file. Aborting installation of corrupted file.",
        ),
        (AddonMessage::DownloadFailed, 18, "Download failed."),
    ];
    for (message, id, text) in cases {
        assert_eq!(message.resource_id(), id);
        assert_eq!(message.text(), text);
    }
}

#[test]
fn winebrowser_command_line_is_system_dir_then_url() {
    assert_eq!(
        winebrowser_command_line(&wide("C:\\windows\\system32"), &wide("http://a.org/x?y=1")),
        wide("C:\\windows\\system32\\winebrowser.exe http://a.org/x?y=1")
    );
    let mut url = wide("http://b");
    url.extend([0, u16::from(b'z')]);
    assert_eq!(
        winebrowser_command_line(&wide("C:\\s"), &url),
        wide("C:\\s\\winebrowser.exe http://b")
    );
}

#[test]
fn verified_download_is_cached_after_failed_msi_including_retry() {
    let log = RefCell::new(Vec::new());
    let file = wide("C:\\download.msi");
    let cache = wide("C:\\cache.msi");
    let outcome = complete_download(
        0,
        Some(&file),
        |path| {
            assert_eq!(path, file);
            log.borrow_mut().push("sha");
            true
        },
        |path, properties| {
            assert_eq!(path, file);
            if properties.is_none() {
                log.borrow_mut().push("install");
                1638
            } else {
                assert_eq!(properties, Some(REINSTALL_PROPERTIES));
                log.borrow_mut().push("retry");
                1603
            }
        },
        || {
            log.borrow_mut().push("ensure cache");
            Some(cache.clone())
        },
        |from, to| {
            assert_eq!(from, file);
            assert_eq!(to, cache);
            log.borrow_mut().push("copy with overwrite");
        },
    );
    assert_eq!(outcome, StopOutcome::Install);
    assert_eq!(outcome.hresult(), 0);
    assert_eq!(
        log.into_inner(),
        [
            "sha",
            "install",
            "retry",
            "ensure cache",
            "copy with overwrite"
        ]
    );
}

#[test]
fn download_failures_skip_install_and_cache_and_missing_cache_skips_copy() {
    let file = wide("C:\\download.msi");
    for (hr, file, valid, expected) in [
        (E_ABORT, Some(file.as_slice()), true, StopOutcome::Aborted),
        (
            E_FAIL,
            Some(file.as_slice()),
            true,
            StopOutcome::DownloadFailed,
        ),
        (0, None, true, StopOutcome::MissingFile),
        (
            0,
            Some(file.as_slice()),
            false,
            StopOutcome::InvalidChecksum,
        ),
    ] {
        let calls = Cell::new(0);
        let outcome = complete_download(
            hr,
            file,
            |_| valid,
            |_, _| {
                calls.set(calls.get() + 1);
                0
            },
            || {
                calls.set(calls.get() + 1);
                Some(wide("cache"))
            },
            |_, _| calls.set(calls.get() + 1),
        );
        assert_eq!(outcome, expected);
        assert_eq!(calls.get(), 0);
    }

    let installs = Cell::new(0);
    let copies = Cell::new(0);
    let outcome = complete_download(
        0,
        Some(&file),
        |_| true,
        |_, _| {
            installs.set(installs.get() + 1);
            0
        },
        || None,
        |_, _| copies.set(copies.get() + 1),
    );
    assert_eq!(outcome, StopOutcome::Install);
    assert_eq!(installs.get(), 1);
    assert_eq!(copies.get(), 0);
}

#[test]
fn download_progress_updates_only_nonzero_values_without_clamping() {
    let mut progress = DownloadProgress {
        position: 0,
        maximum: 100,
    };
    progress.update(12, 200);
    assert_eq!(
        progress,
        DownloadProgress {
            position: 12,
            maximum: 200
        }
    );
    progress.update(0, 0);
    assert_eq!(
        progress,
        DownloadProgress {
            position: 12,
            maximum: 200
        }
    );
    progress.update(400, 0);
    assert_eq!(
        progress,
        DownloadProgress {
            position: 400,
            maximum: 200
        }
    );
    progress.update(0, 500);
    assert_eq!(
        progress,
        DownloadProgress {
            position: 400,
            maximum: 500
        }
    );
}

#[test]
fn cpl_applet_replies_match_appwiz_c() {
    assert_eq!(cpl_getcount(), 1);
    assert_eq!(
        cpl_inquire(),
        CplInfo {
            id_icon: 1,
            id_name: 1,
            id_info: 2,
            data: 0,
        }
    );
}
