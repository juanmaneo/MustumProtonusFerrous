//! Opt-in, real Wine/NT ABI comparison, with no simulated or skipped fallback.
//!
//! Run from the workspace root:
//! `timeout -k 5s 120s cargo test -p mpf-ntdll --test live_runtime_oracle -- --ignored --nocapture`
//!
//! Requires /usr/local/bin/wine, /usr/bin/x86_64-w64-mingw32-gcc and GNU timeout.
//! Builds the adjacent C probe and uses only target/live-runtime-oracle/prefix.
//! A fresh win64 prefix may copy several hundred MiB of installed Wine files;
//! no download, checkout, image, dependency, or automatic deletion is needed.
//! The installed version is printed, not assumed to match a source tag. Zero NT
//! timeouts test atomic state transitions, and the nonowner thread has a 3s join.
//! Exact status differences are failures, including INVALID_PARAMETER versus
//! INVALID_PARAMETER_MIX for wait-all aliases; neither result is normalized.

#![forbid(unsafe_code)]

use std::fmt::Write;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

use mpf_ntdll::runtime::{AccessMask, Runtime, RuntimeError, WaitMode, WaitResult, WaitTimeout};
use mpf_ntdll::sync::EventKind;

const POLL: WaitTimeout = WaitTimeout::Finite(Duration::ZERO);

#[derive(Default)]
struct Trace(Vec<(&'static str, i32)>);

impl Trace {
    fn value(&mut self, name: &'static str, value: i32) {
        self.0.push((name, value));
    }

    fn status<T>(&mut self, name: &'static str, result: Result<T, RuntimeError>) {
        self.value(name, result.map_or_else(RuntimeError::status, |_| 0));
    }

    fn wait(&mut self, name: &'static str, result: Result<WaitResult, RuntimeError>) {
        self.value(
            name,
            result.map_or_else(RuntimeError::status, WaitResult::status),
        );
    }

    fn render(&self) -> String {
        let mut text = String::new();
        for (name, value) in &self.0 {
            writeln!(
                text,
                "{name}={:08x}",
                u32::from_ne_bytes(value.to_ne_bytes())
            )
            .expect("format trace into an owned string");
        }
        text
    }
}

fn wait_any_aliases(trace: &mut Trace) {
    let runtime = Runtime::new();
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready event before blocked event");
    let blocked = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create blocked event");
    let alias = runtime
        .duplicate(&blocked, AccessMask::ALL)
        .expect("alias blocked");
    trace.wait(
        "any.original_index",
        runtime.wait_multiple(&[&blocked, &alias, &ready], WaitMode::Any, POLL),
    );
    trace.value(
        "any.ready_consumed",
        i32::from(
            runtime
                .query_event(&ready)
                .expect("query ready")
                .event_state,
        ),
    );
    trace.value(
        "any.set_alias_previous",
        i32::from(runtime.set_event(&alias).expect("set alias")),
    );
    trace.wait(
        "any.first_alias",
        runtime.wait_multiple(&[&alias, &blocked, &alias], WaitMode::Any, POLL),
    );
    trace.wait("any.signal_consumed_once", runtime.wait(&blocked, POLL));
    trace.value(
        "any.set_original_previous",
        i32::from(runtime.set_event(&blocked).expect("set original")),
    );
    trace.wait(
        "any.repeated_token",
        runtime.wait_multiple(&[&blocked, &blocked, &blocked], WaitMode::Any, POLL),
    );
    trace.wait("any.repeated_consumed_once", runtime.wait(&alias, POLL));
    for handle in [&alias, &blocked, &ready] {
        runtime.close(handle).expect("close wait-any handle");
    }
}

fn wait_all_aliases(trace: &mut Trace) {
    let runtime = Runtime::new();
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready event");
    let alias = runtime
        .duplicate(&ready, AccessMask::ALL)
        .expect("alias ready");
    let units = runtime
        .create_semaphore(2, 3, AccessMask::ALL)
        .expect("create semaphore");
    let units_alias = runtime
        .duplicate(&units, AccessMask::ALL)
        .expect("alias semaphore");
    trace.wait(
        "all.repeated_token",
        runtime.wait_multiple(&[&ready, &ready], WaitMode::All, POLL),
    );
    trace.wait(
        "all.event_alias",
        runtime.wait_multiple(&[&ready, &alias], WaitMode::All, POLL),
    );
    trace.value(
        "all.event_not_consumed",
        i32::from(
            runtime
                .query_event(&ready)
                .expect("query ready")
                .event_state,
        ),
    );
    trace.wait(
        "all.semaphore_alias",
        runtime.wait_multiple(&[&units, &units_alias], WaitMode::All, POLL),
    );
    trace.value(
        "all.semaphore_not_consumed",
        runtime
            .query_semaphore(&units)
            .expect("query semaphore")
            .current_count,
    );
    for handle in [&units_alias, &units, &alias, &ready] {
        runtime.close(handle).expect("close wait-all handle");
    }
}

fn semaphore_atomicity(trace: &mut Trace) {
    let runtime = Runtime::new();
    let units = runtime
        .create_semaphore(2, 3, AccessMask::ALL)
        .expect("create semaphore");
    let alias = runtime
        .duplicate(&units, AccessMask::ALL)
        .expect("alias semaphore");
    let gate = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create gate");
    trace.wait(
        "semaphore.any_alias",
        runtime.wait_multiple(&[&alias, &units, &alias], WaitMode::Any, POLL),
    );
    trace.value(
        "semaphore.one_unit_consumed",
        runtime
            .query_semaphore(&units)
            .expect("query semaphore")
            .current_count,
    );
    let release = runtime.release_semaphore(&alias, 2);
    trace.status("semaphore.release", release);
    trace.value(
        "semaphore.release_previous",
        release.expect("release within limit"),
    );
    trace.status("semaphore.limit", runtime.release_semaphore(&units, 1));
    trace.value(
        "semaphore.limit_count",
        runtime
            .query_semaphore(&alias)
            .expect("query limit state")
            .current_count,
    );
    trace.status(
        "semaphore.overflow",
        runtime.release_semaphore(&alias, i32::MAX),
    );
    trace.value(
        "semaphore.overflow_count",
        runtime
            .query_semaphore(&units)
            .expect("query overflow state")
            .current_count,
    );
    trace.wait(
        "semaphore.all_timeout",
        runtime.wait_multiple(&[&units, &gate], WaitMode::All, POLL),
    );
    trace.value(
        "semaphore.all_timeout_count",
        runtime
            .query_semaphore(&units)
            .expect("query timeout state")
            .current_count,
    );
    trace.value(
        "semaphore.set_gate_previous",
        i32::from(runtime.set_event(&gate).expect("set gate")),
    );
    trace.wait(
        "semaphore.all_success",
        runtime.wait_multiple(&[&units, &gate], WaitMode::All, POLL),
    );
    trace.value(
        "semaphore.all_success_count",
        runtime
            .query_semaphore(&alias)
            .expect("query acquired state")
            .current_count,
    );
    trace.value(
        "semaphore.all_gate_consumed",
        i32::from(runtime.query_event(&gate).expect("query gate").event_state),
    );
    for handle in [&gate, &alias, &units] {
        runtime
            .close(handle)
            .expect("close semaphore scenario handle");
    }
}

fn event_shared_state(trace: &mut Trace) {
    let runtime = Runtime::new();
    let source = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create manual event");
    let alias = runtime
        .duplicate(&source, AccessMask::ALL)
        .expect("alias event");
    trace.value(
        "event.set_alias_previous",
        i32::from(runtime.set_event(&alias).expect("set alias")),
    );
    trace.value(
        "event.source_state",
        i32::from(
            runtime
                .query_event(&source)
                .expect("query source")
                .event_state,
        ),
    );
    trace.wait("event.source_wait", runtime.wait(&source, POLL));
    trace.wait("event.alias_wait", runtime.wait(&alias, POLL));
    trace.value(
        "event.reset_source_previous",
        i32::from(runtime.reset_event(&source).expect("reset source")),
    );
    trace.value(
        "event.alias_reset_state",
        i32::from(
            runtime
                .query_event(&alias)
                .expect("query alias")
                .event_state,
        ),
    );
    runtime.close(&source).expect("close source only");
    trace.value(
        "event.surviving_alias_previous",
        i32::from(runtime.set_event(&alias).expect("set surviving alias")),
    );
    trace.wait("event.surviving_alias_wait", runtime.wait(&alias, POLL));
    runtime.close(&alias).expect("close surviving alias");
}

fn access_ordering(trace: &mut Trace) {
    let runtime = Runtime::new();
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready event");
    let denied = runtime
        .duplicate(&ready, AccessMask::QUERY_STATE)
        .expect("query-only alias");
    let closed = runtime
        .duplicate(&ready, AccessMask::ALL)
        .expect("closeable alias");
    let units = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create semaphore");
    let no_rights = runtime
        .duplicate(&units, AccessMask::NONE)
        .expect("zero-rights alias");
    runtime.close(&closed).expect("invalidate alias");
    trace.wait(
        "access.later_alias_denied",
        runtime.wait_multiple(&[&ready, &denied], WaitMode::Any, POLL),
    );
    trace.value(
        "access.denied_preserves_signal",
        i32::from(
            runtime
                .query_event(&ready)
                .expect("query denied state")
                .event_state,
        ),
    );
    trace.wait(
        "access.later_alias_invalid",
        runtime.wait_multiple(&[&ready, &ready, &closed], WaitMode::Any, POLL),
    );
    trace.value(
        "access.invalid_preserves_signal",
        i32::from(
            runtime
                .query_event(&ready)
                .expect("query invalid state")
                .event_state,
        ),
    );
    trace.status("access.modify_denied", runtime.set_event(&denied));
    trace.status("access.type_before_modify", runtime.set_event(&no_rights));
    trace.status("access.type_before_query", runtime.query_event(&no_rights));
    trace.status(
        "access.parameter_before_rights",
        runtime.release_semaphore(&no_rights, 0),
    );
    trace.status(
        "access.semaphore_modify_denied",
        runtime.release_semaphore(&no_rights, 1),
    );
    trace.status(
        "access.parameter_before_handle",
        runtime.release_semaphore(&closed, 0),
    );
    trace.status(
        "access.negative_before_handle",
        runtime.release_semaphore(&closed, -1),
    );
    trace.status(
        "access.positive_invalid_handle",
        runtime.release_semaphore(&closed, 1),
    );
    trace.wait("access.valid_signal_survives", runtime.wait(&ready, POLL));
    for handle in [&no_rights, &units, &denied, &ready] {
        runtime.close(handle).expect("close access scenario handle");
    }
}

fn mutant_permissions(trace: &mut Trace) {
    let runtime = Runtime::new();
    let owned = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let alias = runtime
        .duplicate(&owned, AccessMask::NONE)
        .expect("zero-rights mutant alias");
    trace.wait("mutant.no_rights_wait", runtime.wait(&alias, POLL));
    let shared_runtime = runtime.clone();
    let worker_alias = alias.clone();
    let worker = thread::spawn(move || shared_runtime.release_mutex(&worker_alias));
    trace.status(
        "mutant.nonowner_release",
        worker.join().expect("join nonowner thread"),
    );
    let release = runtime.release_mutex(&alias);
    trace.status("mutant.owner_release_no_rights", release);
    trace.value(
        "mutant.release_previous",
        release.expect("owner releases without access bits"),
    );
    trace.status("mutant.unowned_release", runtime.release_mutex(&alias));
    trace.wait("mutant.reacquire", runtime.wait(&owned, POLL));
    trace.status(
        "mutant.release_again_no_rights",
        runtime.release_mutex(&alias),
    );
    runtime.close(&alias).expect("close mutant alias");
    runtime.close(&owned).expect("close mutant source");
}

fn checked_output(command: &mut Command) -> Output {
    let output = command.output().expect("launch bounded external command");
    assert!(
        output.status.success(),
        "{command:?} failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    if !output.stderr.is_empty() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
    }
    output
}

fn wine_command(prefix: &Path) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=3s", "75s", "/usr/local/bin/wine"])
        .env("WINEPREFIX", prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        // Disable optional installers/menu integration, not synchronization.
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    command
}

#[test]
#[ignore = "requires real Wine and MinGW; run explicitly with --ignored --nocapture"]
fn live_wine_matches_runtime() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = manifest
        .parent()
        .and_then(Path::parent)
        .expect("crate is below workspace/crates");
    let artifacts = project.join("target/live-runtime-oracle");
    std::fs::create_dir_all(&artifacts).expect("create dedicated artifact directory");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("sync-probe.exe");
    let source = manifest.join("tests/live_runtime/sync_probe.c");
    let version = checked_output(wine_command(&prefix).arg("--version"));
    eprintln!(
        "Live oracle: {}prefix: {}",
        String::from_utf8_lossy(&version.stdout),
        prefix.display()
    );
    checked_output(
        Command::new("/usr/bin/timeout")
            .args(["--kill-after=3s", "20s", "/usr/bin/x86_64-w64-mingw32-gcc"])
            .args([
                "-std=gnu23",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wshadow",
                "-Wstrict-prototypes",
                "-Wmissing-prototypes",
                "-Wvla",
                "-Wimplicit-fallthrough",
            ])
            .arg(&source)
            .args(["-o"])
            .arg(&executable)
            .arg("-lntdll"),
    );
    let native = checked_output(wine_command(&prefix).arg(&executable));
    let live_trace =
        String::from_utf8(native.stdout).expect("native probe emits UTF-8 observations");
    std::fs::write(artifacts.join("wine.trace"), &live_trace)
        .expect("retain the actual Wine observations");
    let mut runtime_trace = Trace::default();
    wait_any_aliases(&mut runtime_trace);
    wait_all_aliases(&mut runtime_trace);
    semaphore_atomicity(&mut runtime_trace);
    event_shared_state(&mut runtime_trace);
    access_ordering(&mut runtime_trace);
    mutant_permissions(&mut runtime_trace);
    let expected_trace = runtime_trace.render();
    std::fs::write(artifacts.join("runtime.trace"), &expected_trace)
        .expect("retain the current public Runtime observations");
    print!("{live_trace}");
    // Windows stdout uses CRLF; compare observations verbatim, not text-mode newlines.
    assert_eq!(
        live_trace.lines().collect::<Vec<_>>(),
        expected_trace.lines().collect::<Vec<_>>(),
        "native NT ABI observations must exactly match the public Runtime trace; compare target/live-runtime-oracle/{{wine,runtime}}.trace"
    );
    eprintln!("{} live observations match Runtime", runtime_trace.0.len());
}
