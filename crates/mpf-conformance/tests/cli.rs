//! Runs the real `mpf-conformance` binary: the Phase 2 gate is the process
//! exit code, and this is the only way to exercise `main` itself.
//! Oracle tests here exercise configuration and failure reporting, not Wine agreement.

use std::path::Path;
use std::process::Command;

fn oracle_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mpf-conformance"));
    command
        .args(["--oracle", "winhttp"])
        .env("MPF_WINE_ORACLE_IMAGE", "mpf-config-test:no-live-wine");
    command
}

fn missing_runtime() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no such container runtime")
}

#[cfg(unix)]
fn synthetic_runtime(script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the test clock is after the Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "mpf-conformance synthetic runtime {}-{nonce}",
        std::process::id()
    ));
    // Retain fixtures because the workspace rules prohibit deleting files.
    std::fs::create_dir(&directory).expect("a fresh synthetic runtime directory is created");
    let program = directory.join("docker");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n"))
        .expect("the synthetic runtime script is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700))
        .expect("the synthetic runtime script is executable");
    program
}

#[test]
fn the_binary_runs_every_case_and_exits_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_mpf-conformance"))
        .env("MPF_CONTAINER_RUNTIME", "")
        .env("MPF_WINE_ORACLE_IMAGE", "")
        .output()
        .expect("the conformance binary starts");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(stdout.contains("ok 1 - "), "{stdout}");
    assert!(!stdout.contains("not ok"), "{stdout}");
    assert!(stdout.contains(", 0 failed, "), "{stdout}");
    assert!(!stderr.contains("Wine oracle command:"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn unset_oracle_configuration_uses_defaults_without_requiring_a_real_runtime() {
    let program = synthetic_runtime(r#"printf 'synthetic-arg=<%s>\n' "$@"; exit 125"#);
    let output = Command::new(env!("CARGO_BIN_EXE_mpf-conformance"))
        .args(["--oracle", "winhttp"])
        .env_remove("MPF_CONTAINER_RUNTIME")
        .env_remove("MPF_WINE_ORACLE_IMAGE")
        .env(
            "PATH",
            program.parent().expect("the fixture has a directory"),
        )
        .output()
        .expect("the conformance binary starts with isolated default configuration");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("Wine oracle command: \"docker\""),
        "{stderr}"
    );
    assert!(
        stderr.contains("synthetic-arg=<mpf-wine-oracle:bookworm>"),
        "the default image should reach the synthetic runtime: {stderr}"
    );
    assert!(
        stderr.contains("Wine oracle container failed ("),
        "{stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
}

#[test]
fn a_missing_configured_runtime_fails_with_the_selected_command_and_os_error() {
    let program = missing_runtime();
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a missing oracle runtime");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&format!("{program:?}")), "{stderr}");
    assert!(stderr.contains("mpf-config-test:no-live-wine"), "{stderr}");
    assert!(stderr.contains("\"winhttp\""), "{stderr}");
    assert!(stderr.contains("kind=NotFound"), "{stderr}");
    assert!(stderr.contains("os_error=Some("), "{stderr}");
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(stderr.contains("MPF_CONTAINER_RUNTIME"), "{stderr}");
    assert!(stderr.contains("MPF_WINE_ORACLE_IMAGE"), "{stderr}");
    assert!(stderr.contains("SOURCES.md"), "{stderr}");
    assert!(!stderr.contains("docker build"), "{stderr}");
    assert!(
        output.stdout.is_empty(),
        "a missing oracle cannot report a match"
    );
}

#[test]
fn an_empty_runtime_override_is_an_error_not_a_default() {
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", "")
        .output()
        .expect("the conformance binary starts with an empty runtime override");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("MPF_CONTAINER_RUNTIME must not be empty"),
        "{stderr}"
    );
    assert!(!stderr.contains("Wine oracle command:"), "{stderr}");
}

#[test]
fn an_empty_image_override_fails_before_launching_the_runtime() {
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", missing_runtime())
        .env("MPF_WINE_ORACLE_IMAGE", "")
        .output()
        .expect("the conformance binary starts with an empty image override");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("MPF_WINE_ORACLE_IMAGE must not be empty"),
        "{stderr}"
    );
    assert!(!stderr.contains("Wine oracle command:"), "{stderr}");
}

#[test]
fn a_runtime_process_failure_keeps_the_status_and_child_diagnostics() {
    let output = oracle_command()
        .env(
            "MPF_CONTAINER_RUNTIME",
            env!("CARGO_BIN_EXE_mpf-conformance"),
        )
        .output()
        .expect("the conformance binary starts with itself as a failing runtime");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("Wine oracle container failed ("),
        "{stderr}"
    );
    assert!(
        stderr.contains("exit status: 2") || stderr.contains("exit code: 2"),
        "child usage exit status is retained: {stderr}"
    );
    assert!(
        stderr.contains("stdout:\n\nstderr:\nusage: mpf-conformance"),
        "{stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_successful_non_oracle_process_does_not_pass_the_oracle_check() {
    let image = "config test image; not a shell command";
    let program = synthetic_runtime(r#"printf 'synthetic-arg=<%s>\n' "$@""#);
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .env("MPF_WINE_ORACLE_IMAGE", image)
        .output()
        .expect("the conformance binary starts with a transport-only argument reporter");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&format!("{image:?}")), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "synthetic-arg=<run>\nsynthetic-arg=<--rm>\nsynthetic-arg=<--pull=never>\nsynthetic-arg=<--network>\nsynthetic-arg=<none>\nsynthetic-arg=<-->\nsynthetic-arg=<{image}>\nsynthetic-arg=<winhttp>\n"
        )),
        "the selected arguments should reach the runtime with their boundaries intact: {stderr}"
    );
    assert!(stderr.contains("did not report its version"), "{stderr}");
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(
        output.stdout.is_empty(),
        "an argument reporter is not evidence of Wine agreement"
    );
}

#[test]
fn an_unknown_probe_is_a_usage_error_even_with_unusable_oracle_configuration() {
    let output = Command::new(env!("CARGO_BIN_EXE_mpf-conformance"))
        .args(["--oracle", "no-such-probe"])
        .env("MPF_CONTAINER_RUNTIME", "")
        .env("MPF_WINE_ORACLE_IMAGE", "")
        .output()
        .expect("the conformance binary starts for an unknown probe");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("unknown oracle probe: no-such-probe"),
        "{stderr}"
    );
    assert!(!stderr.contains("Wine oracle command:"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_non_utf8_runtime_override_is_not_silently_replaced_by_docker() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let mut program_bytes = missing_runtime().into_os_string().into_vec();
    program_bytes.push(0xff);
    let program = OsString::from_vec(program_bytes);
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a native non-UTF-8 runtime path");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics escape native path bytes");
    let expected_program = format!("{:?}", Command::new(&program));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&expected_program), "{stderr}");
    assert!(stderr.contains("kind=NotFound"), "{stderr}");
    assert!(
        !stderr.contains("Wine oracle command: \"docker\""),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn a_non_utf8_image_override_is_not_silently_replaced_by_the_default() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let image = OsString::from_vec(b"explicit-image-\xff".to_vec());
    let program = synthetic_runtime(
        r#"printf 'synthetic-image=<%s>\n' "$7"; printf 'synthetic runtime: invalid image reference\n' >&2; exit 125"#,
    );
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .env("MPF_WINE_ORACLE_IMAGE", &image)
        .output()
        .expect("the conformance binary starts with a native non-UTF-8 image override");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics escape native image bytes");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&format!("{image:?}")), "{stderr}");
    assert!(
        stderr.contains("synthetic-image=<explicit-image-\u{fffd}>"),
        "the native image bytes should reach the runtime, not a fallback: {stderr}"
    );
    assert!(stderr.contains("invalid image reference"), "{stderr}");
    assert!(
        stderr.contains("Wine oracle container failed ("),
        "{stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(
        !stderr.contains("failed to start container runtime"),
        "{stderr}"
    );
    assert!(!stderr.contains("mpf-wine-oracle:bookworm"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn an_image_override_cannot_replace_the_no_pull_option() {
    let program = synthetic_runtime(r#"printf 'synthetic-arg=<%s>\n' "$@"; exit 125"#);
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .env("MPF_WINE_ORACLE_IMAGE", "--pull=always")
        .output()
        .expect("the conformance binary starts with an option-like image name");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("synthetic-arg=<--pull=never>\n"),
        "the no-pull option should remain selected: {stderr}"
    );
    assert!(
        stderr.contains(
            "synthetic-arg=<-->\nsynthetic-arg=<--pull=always>\nsynthetic-arg=<winhttp>\n"
        ),
        "the image should follow the end-of-options separator: {stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_missing_local_image_fails_with_the_child_status_and_diagnostics() {
    let program = synthetic_runtime(
        "printf 'synthetic runtime: image is absent locally; pulling is disabled\\n' >&2; exit 125",
    );
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a synthetic missing-image runtime");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("\"--pull=never\""), "{stderr}");
    assert!(stderr.contains("mpf-config-test:no-live-wine"), "{stderr}");
    assert!(stderr.contains("exit status: 125"), "{stderr}");
    assert!(
        stderr.contains("image is absent locally; pulling is disabled"),
        "{stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(
        output.stdout.is_empty(),
        "a missing image cannot report a match"
    );
}

#[cfg(unix)]
#[test]
fn invalid_version_responses_fail_even_when_observations_match() {
    for (description, script, diagnostic) in [
        ("empty output", "", "did not report its version"),
        (
            "missing version",
            r"printf 'crack=0 error=12005\n'",
            "did not report its version",
        ),
        (
            "version not first",
            r"printf 'crack=0 error=12005\noracle_version=synthetic\n'",
            "did not report its version",
        ),
        (
            "empty version",
            r"printf 'oracle_version=\ncrack=0 error=12005\n'",
            "did not report its version",
        ),
        (
            "blank version",
            r"printf 'oracle_version= \t\ncrack=0 error=12005\n'",
            "did not report its version",
        ),
        (
            "non-UTF-8 version",
            r"printf 'oracle_version=\377\ncrack=0 error=12005\n'",
            "stdout is not UTF-8",
        ),
        (
            "non-UTF-8 observation",
            r"printf 'oracle_version=synthetic\ncrack=0 error=1200\377\n'",
            "stdout is not UTF-8",
        ),
    ] {
        let program = synthetic_runtime(&format!(
            "{script}\nprintf 'synthetic version diagnostics\\n' >&2"
        ));
        let output = oracle_command()
            .env("MPF_CONTAINER_RUNTIME", &program)
            .output()
            .expect("the conformance binary starts with a synthetic version response");
        let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
        assert_eq!(output.status.code(), Some(1), "{description}: {stderr}");
        assert!(stderr.contains(diagnostic), "{description}: {stderr}");
        assert!(stderr.contains("stdout:\n"), "{description}: {stderr}");
        assert!(
            stderr.contains("stderr:\nsynthetic version diagnostics"),
            "{description}: {stderr}"
        );
        assert!(
            stderr.contains("failed, not skipped"),
            "{description}: {stderr}"
        );
        assert!(
            output.stdout.is_empty(),
            "{description}: malformed metadata cannot report a match"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_synthetic_matching_response_exercises_success_without_claiming_live_wine() {
    let program = synthetic_runtime(
        r"printf 'oracle_version=synthetic-transport-only\r\ncrack=0 error=12005\r\n'",
    );
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a synthetic matching response");
    let stdout = String::from_utf8(output.stdout).expect("the success report is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(
        stdout.contains("Wine oracle: synthetic-transport-only"),
        "{stdout}"
    );
    assert!(
        stdout.contains("winhttp oracle: all 1 observations match"),
        "{stdout}"
    );
    assert!(!stderr.contains("failed, not skipped"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_synthetic_observation_mismatch_is_a_failure() {
    let program = synthetic_runtime(r"printf 'oracle_version=synthetic\ncrack=1 port=80\n'");
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a synthetic mismatching response");
    let stdout = String::from_utf8(output.stdout).expect("the version report is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stderr.contains("winhttp behavior differs"), "{stderr}");
    assert!(
        stderr.contains("--- Rust ---\ncrack=0 error=12005"),
        "{stderr}"
    );
    assert!(stderr.contains("--- Wine ---\ncrack=1 port=80"), "{stderr}");
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(!stdout.contains("observations match"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_failed_synthetic_version_query_cannot_be_hidden_by_matching_observations() {
    let program = synthetic_runtime(
        r"printf 'oracle_version=synthetic\ncrack=0 error=12005\n'; printf 'synthetic version query failed\n' >&2; exit 3",
    );
    let output = oracle_command()
        .env("MPF_CONTAINER_RUNTIME", &program)
        .output()
        .expect("the conformance binary starts with a synthetic failed version query");
    let stderr = String::from_utf8(output.stderr).expect("diagnostics are UTF-8");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("exit status: 3"), "{stderr}");
    assert!(stderr.contains("oracle_version=synthetic"), "{stderr}");
    assert!(stderr.contains("crack=0 error=12005"), "{stderr}");
    assert!(
        stderr.contains("stderr:\nsynthetic version query failed"),
        "{stderr}"
    );
    assert!(stderr.contains("failed, not skipped"), "{stderr}");
    assert!(
        output.stdout.is_empty(),
        "a failed query cannot report a match"
    );
}
