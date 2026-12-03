//! Live checks against the supplied x86-64 Wine oracle.
//!
//! The probe resolves exports by name, so ordinal-only lookups are not covered. Both
//! `stubprobe.exe` and the oracle DLL are x86-64; other architectures are also out of scope.

use std::{
    path::PathBuf,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use mpf_regapi::{ExportKind, StubException, EXPORTS};

const PROBE_BATCH_SIZE: usize = 8;
const PROBE_TIMEOUT: Duration = Duration::from_secs(60);

/// Model calls in the same order as the public export table. Probe names always come from EXPORTS.
const MODEL_CALLS: [fn() -> StubException; 69] = [
    mpf_regapi::reg_build_number_query,
    mpf_regapi::reg_cd_create_a,
    mpf_regapi::reg_cd_create_w,
    mpf_regapi::reg_cd_delete_a,
    mpf_regapi::reg_cd_delete_w,
    mpf_regapi::reg_cd_enumerate_a,
    mpf_regapi::reg_cd_enumerate_w,
    mpf_regapi::reg_cd_query_a,
    mpf_regapi::reg_cd_query_w,
    mpf_regapi::reg_close_server,
    mpf_regapi::reg_console_shadow_query_a,
    mpf_regapi::reg_console_shadow_query_w,
    mpf_regapi::reg_default_user_config_query_a,
    mpf_regapi::reg_default_user_config_query_w,
    mpf_regapi::reg_deny_ts_connections_policy,
    mpf_regapi::reg_free_utility_command_list,
    mpf_regapi::reg_get_machine_policy,
    mpf_regapi::reg_get_machine_policy_ex,
    mpf_regapi::reg_get_t_server_version,
    mpf_regapi::reg_get_user_config_from_user_parameters,
    mpf_regapi::reg_get_user_policy,
    mpf_regapi::reg_is_machine_in_help_mode,
    mpf_regapi::reg_is_machine_policy_allow_help,
    mpf_regapi::reg_is_t_server,
    mpf_regapi::reg_merge_user_config_with_user_parameters,
    mpf_regapi::reg_open_server_a,
    mpf_regapi::reg_open_server_w,
    mpf_regapi::reg_pd_create_a,
    mpf_regapi::reg_pd_create_w,
    mpf_regapi::reg_pd_delete_a,
    mpf_regapi::reg_pd_delete_w,
    mpf_regapi::reg_pd_enumerate_a,
    mpf_regapi::reg_pd_enumerate_w,
    mpf_regapi::reg_pd_query_a,
    mpf_regapi::reg_pd_query_w,
    mpf_regapi::reg_query_oem_id,
    mpf_regapi::reg_query_utility_command_list,
    mpf_regapi::reg_sam_user_config,
    mpf_regapi::reg_user_config_delete,
    mpf_regapi::reg_user_config_query,
    mpf_regapi::reg_user_config_rename,
    mpf_regapi::reg_user_config_set,
    mpf_regapi::reg_wd_create_a,
    mpf_regapi::reg_wd_create_w,
    mpf_regapi::reg_wd_delete_a,
    mpf_regapi::reg_wd_delete_w,
    mpf_regapi::reg_wd_enumerate_a,
    mpf_regapi::reg_wd_enumerate_w,
    mpf_regapi::reg_wd_query_a,
    mpf_regapi::reg_wd_query_w,
    mpf_regapi::reg_win_station_access_check,
    mpf_regapi::reg_win_station_create_a,
    mpf_regapi::reg_win_station_create_w,
    mpf_regapi::reg_win_station_delete_a,
    mpf_regapi::reg_win_station_delete_w,
    mpf_regapi::reg_win_station_enumerate_a,
    mpf_regapi::reg_win_station_enumerate_w,
    mpf_regapi::reg_win_station_query_a,
    mpf_regapi::reg_win_station_query_default_security,
    mpf_regapi::reg_win_station_query_ex,
    mpf_regapi::reg_win_station_query_num_value_w,
    mpf_regapi::reg_win_station_query_security_a,
    mpf_regapi::reg_win_station_query_security_w,
    mpf_regapi::reg_win_station_query_value_w,
    mpf_regapi::reg_win_station_query_w,
    mpf_regapi::reg_win_station_set_num_value_w,
    mpf_regapi::reg_win_station_set_security_a,
    mpf_regapi::reg_win_station_set_security_w,
    mpf_regapi::wait_for_ts_connections_policy_changes,
];

struct OraclePaths {
    project_root: PathBuf,
    wine: PathBuf,
    probe: PathBuf,
    prefix: PathBuf,
    dll_path: PathBuf,
}

fn oracle_paths() -> OraclePaths {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir
        .join("../..")
        .canonicalize()
        .expect("resolve project root from CARGO_MANIFEST_DIR");
    let oracle_dir = project_root.join("target/oracle");
    let oracle_dll = oracle_dir.join("wine-build/dlls/regapi/x86_64-windows/regapi.dll");
    assert!(
        oracle_dll.is_file(),
        "missing x86-64 oracle DLL {}",
        oracle_dll.display()
    );

    OraclePaths {
        project_root,
        wine: oracle_dir
            .join("wine-build/wine")
            .canonicalize()
            .expect("resolve target/oracle/wine-build/wine"),
        probe: oracle_dir
            .join("probes/stubprobe.exe")
            .canonicalize()
            .expect("resolve target/oracle/probes/stubprobe.exe"),
        prefix: oracle_dir
            .join("prefix")
            .canonicalize()
            .expect("resolve target/oracle/prefix"),
        dll_path: oracle_dir
            .join("wine-build/dlls")
            .canonicalize()
            .expect("resolve target/oracle/wine-build/dlls"),
    }
}

#[test]
fn live_wine_stub_rows_match_rust_model() {
    assert_eq!(EXPORTS.len(), MODEL_CALLS.len());

    let names: Vec<_> = EXPORTS
        .iter()
        .map(|&(name, kind)| {
            assert_eq!(kind, ExportKind::Stub, "unexpected non-stub export {name}");
            name
        })
        .collect();

    let paths = oracle_paths();
    for (batch_index, batch_names) in names.chunks(PROBE_BATCH_SIZE).enumerate() {
        let model_start = batch_index * PROBE_BATCH_SIZE;
        let models = &MODEL_CALLS[model_start..model_start + batch_names.len()];
        let output = run_probe(&paths, batch_names, batch_index + 1);
        let stdout = normalize_crlf(&output.stdout);
        let stderr = normalize_crlf(&output.stderr);

        assert!(
            output.status.success(),
            "Wine probe batch {} exited with {}; stdout:\n{}\nstderr:\n{}",
            batch_index + 1,
            output.status,
            stdout,
            stderr
        );

        let expected: Vec<_> = batch_names
            .iter()
            .zip(models)
            .map(|(&name, model)| format_row(name, model()))
            .collect();
        let expected: Vec<_> = expected.iter().map(String::as_str).collect();
        let actual: Vec<_> = stdout.lines().collect();
        assert_eq!(
            actual,
            expected,
            "live Wine rows differ in batch {} (stderr:\n{})",
            batch_index + 1,
            stderr
        );
    }
}

fn run_probe(paths: &OraclePaths, names: &[&str], batch_number: usize) -> Output {
    let mut command = Command::new(&paths.wine);
    command
        .current_dir(&paths.project_root)
        .arg(&paths.probe)
        .arg("regapi.dll")
        .args(names)
        .env("WINEPREFIX", &paths.prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &paths.dll_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command.spawn().unwrap_or_else(|error| {
        panic!(
            "failed to start {} for probe batch {}: {error}",
            paths.wine.display(),
            batch_number
        )
    });
    let started = Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child.wait_with_output().unwrap_or_else(|error| {
                    panic!("failed to collect Wine probe batch {batch_number}: {error}")
                });
            }
            Ok(None) if started.elapsed() < PROBE_TIMEOUT => {
                thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = child.kill();
                let output = child.wait_with_output().unwrap_or_else(|error| {
                    panic!("failed to collect timed-out Wine probe batch {batch_number}: {error}")
                });
                panic!(
                    "Wine probe batch {batch_number} exceeded {PROBE_TIMEOUT:?}; stdout:\n{}\nstderr:\n{}",
                    normalize_crlf(&output.stdout),
                    normalize_crlf(&output.stderr)
                );
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed while waiting for Wine probe batch {batch_number}: {error}");
            }
        }
    }
}

fn format_row(export: &str, model: StubException) -> String {
    format!(
        "{export} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
        model.code, model.flags, model.number_parameters, model.module, model.function
    )
}

fn normalize_crlf(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}
