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

use mpf_ntdll::runtime::{
    AccessMask, Handle, Runtime, RuntimeError, WaitMode, WaitResult, WaitTimeout,
};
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

    fn event_state(&mut self, name: &'static str, runtime: &Runtime, handle: &Handle) {
        self.value(
            name,
            i32::from(
                runtime
                    .query_event(handle)
                    .expect("query event observation")
                    .event_state,
            ),
        );
    }

    fn semaphore_count(&mut self, name: &'static str, runtime: &Runtime, handle: &Handle) {
        self.value(
            name,
            runtime
                .query_semaphore(handle)
                .expect("query semaphore observation")
                .current_count,
        );
    }

    fn mutant_count(&mut self, name: &'static str, runtime: &Runtime, handle: &Handle) {
        self.value(
            name,
            runtime
                .query_mutex(handle)
                .expect("query mutant observation")
                .current_count,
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

fn signal_wait_validation(trace: &mut Trace) {
    let runtime = Runtime::new();
    let mutant_access = AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE);
    let source = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create signal event");
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait event");
    let denied_signal = runtime
        .duplicate(&source, AccessMask::QUERY_STATE)
        .expect("create nonmodifiable signal alias");
    let denied_wait = runtime
        .duplicate(&ready, AccessMask::QUERY_STATE)
        .expect("create nonwaitable target alias");
    let full = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("create full semaphore");
    let denied_semaphore = runtime
        .duplicate(&full, AccessMask::QUERY_STATE)
        .expect("create nonmodifiable semaphore alias");
    let unowned = runtime
        .create_mutex(false, mutant_access)
        .expect("create unowned mutant");
    let owned = runtime
        .create_mutex(true, mutant_access)
        .expect("create owned mutant");
    let zero_rights = runtime
        .duplicate(&owned, AccessMask::NONE)
        .expect("create zero-rights mutant alias");
    let invalid_signal = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create closeable signal");
    let invalid_wait = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create closeable target");
    runtime
        .close(&invalid_signal)
        .expect("invalidate signal handle");
    runtime
        .close(&invalid_wait)
        .expect("invalidate wait handle");
    trace.wait(
        "sw.invalid_signal_ready",
        runtime.signal_and_wait(&invalid_signal, &ready, POLL),
    );
    trace.wait(
        "sw.signal_invalid_wait",
        runtime.signal_and_wait(&source, &invalid_wait, POLL),
    );
    trace.event_state("sw.invalid_wait_source_state", &runtime, &source);
    trace.wait(
        "sw.both_invalid",
        runtime.signal_and_wait(&invalid_signal, &invalid_wait, POLL),
    );
    trace.wait(
        "sw.denied_signal_invalid_wait",
        runtime.signal_and_wait(&denied_signal, &invalid_wait, POLL),
    );
    trace.wait(
        "sw.invalid_signal_denied_wait",
        runtime.signal_and_wait(&invalid_signal, &denied_wait, POLL),
    );
    trace.wait(
        "sw.signal_denied_wait",
        runtime.signal_and_wait(&source, &denied_wait, POLL),
    );
    trace.event_state("sw.denied_wait_source_state", &runtime, &source);
    trace.wait(
        "sw.denied_signal_ready",
        runtime.signal_and_wait(&denied_signal, &ready, POLL),
    );
    trace.wait(
        "sw.full_invalid_wait",
        runtime.signal_and_wait(&full, &invalid_wait, POLL),
    );
    trace.wait(
        "sw.full_denied_wait",
        runtime.signal_and_wait(&full, &denied_wait, POLL),
    );
    trace.wait(
        "sw.denied_semaphore_invalid_wait",
        runtime.signal_and_wait(&denied_semaphore, &invalid_wait, POLL),
    );
    trace.wait(
        "sw.unowned_invalid_wait",
        runtime.signal_and_wait(&unowned, &invalid_wait, POLL),
    );
    trace.wait(
        "sw.unowned_denied_wait",
        runtime.signal_and_wait(&unowned, &denied_wait, POLL),
    );
    trace.wait(
        "sw.owned_invalid_wait",
        runtime.signal_and_wait(&zero_rights, &invalid_wait, POLL),
    );
    trace.mutant_count("sw.invalid_wait_mutant_count", &runtime, &owned);
    trace.event_state("sw.validation_ready_state", &runtime, &ready);
    trace.semaphore_count("sw.validation_full_count", &runtime, &full);
    for handle in [
        &zero_rights,
        &owned,
        &unowned,
        &denied_semaphore,
        &full,
        &denied_wait,
        &denied_signal,
        &ready,
        &source,
    ] {
        runtime
            .close(handle)
            .expect("close signal-and-wait validation handle");
    }
}

fn signal_wait_effects(trace: &mut Trace) {
    let runtime = Runtime::new();
    let source = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create signal event");
    let blocked = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create blocked target");
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready target");
    let units = runtime
        .create_semaphore(0, 2, AccessMask::ALL)
        .expect("create semaphore");
    let full = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("create full semaphore");
    let owned = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let zero_rights = runtime
        .duplicate(&owned, AccessMask::NONE)
        .expect("create zero-rights mutant alias");
    trace.wait(
        "sw.event_timeout",
        runtime.signal_and_wait(
            &source,
            &blocked,
            WaitTimeout::Finite(Duration::from_millis(15)),
        ),
    );
    trace.event_state("sw.timeout_source_state", &runtime, &source);
    trace.event_state("sw.timeout_target_state", &runtime, &blocked);
    runtime.reset_event(&source).expect("reset signal event");
    trace.wait(
        "sw.event_ready",
        runtime.signal_and_wait(&source, &ready, POLL),
    );
    trace.event_state("sw.ready_source_state", &runtime, &source);
    trace.event_state("sw.ready_target_state", &runtime, &ready);
    trace.wait(
        "sw.semaphore_timeout",
        runtime.signal_and_wait(&units, &blocked, POLL),
    );
    trace.semaphore_count("sw.timeout_semaphore_count", &runtime, &units);
    runtime.set_event(&ready).expect("prepare ready target");
    trace.wait(
        "sw.semaphore_ready",
        runtime.signal_and_wait(&units, &ready, POLL),
    );
    trace.semaphore_count("sw.ready_semaphore_count", &runtime, &units);
    trace.event_state("sw.semaphore_target_state", &runtime, &ready);
    runtime
        .set_event(&ready)
        .expect("prepare full-semaphore target");
    trace.wait(
        "sw.semaphore_full_ready",
        runtime.signal_and_wait(&full, &ready, POLL),
    );
    trace.semaphore_count("sw.full_semaphore_count", &runtime, &full);
    trace.event_state("sw.full_target_state", &runtime, &ready);
    trace.wait(
        "sw.zero_rights_mutant_blocked",
        runtime.signal_and_wait(&zero_rights, &blocked, POLL),
    );
    trace.mutant_count("sw.zero_rights_mutant_count", &runtime, &owned);
    trace.wait(
        "sw.zero_rights_mutant_retry",
        runtime.signal_and_wait(&zero_rights, &ready, POLL),
    );
    trace.event_state("sw.zero_rights_target_state", &runtime, &ready);
    trace.wait("sw.mutant_reacquire", runtime.wait(&owned, POLL));
    trace.wait(
        "sw.zero_rights_mutant_ready",
        runtime.signal_and_wait(&zero_rights, &ready, POLL),
    );
    trace.mutant_count("sw.ready_mutant_count", &runtime, &owned);
    trace.event_state("sw.mutant_target_state", &runtime, &ready);
    for handle in [
        &zero_rights,
        &owned,
        &full,
        &units,
        &ready,
        &blocked,
        &source,
    ] {
        runtime
            .close(handle)
            .expect("close signal-and-wait effect handle");
    }
}

fn signal_wait_access_bits(trace: &mut Trace) {
    let runtime = Runtime::new();
    let mutant_access = AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE);
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready target");
    let blocked = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create blocked target");
    let source = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create signal event");
    let modifier = runtime
        .duplicate(&source, AccessMask::MODIFY_STATE)
        .expect("create modify-only event alias");
    let units = runtime
        .create_semaphore(0, 2, AccessMask::ALL)
        .expect("create semaphore");
    let semaphore_modifier = runtime
        .duplicate(&units, AccessMask::MODIFY_STATE)
        .expect("create modify-only semaphore alias");
    let query_owned = runtime
        .create_mutex(true, mutant_access)
        .expect("create query-case mutant");
    let query_alias = runtime
        .duplicate(&query_owned, AccessMask::QUERY_STATE)
        .expect("create query-only mutant alias");
    let sync_owned = runtime
        .create_mutex(true, mutant_access)
        .expect("create synchronize-case mutant");
    let sync_alias = runtime
        .duplicate(&sync_owned, AccessMask::SYNCHRONIZE)
        .expect("create synchronize-only mutant alias");
    let unowned = runtime
        .create_mutex(false, mutant_access)
        .expect("create unowned mutant");
    trace.wait(
        "sw.modify_only_event",
        runtime.signal_and_wait(&modifier, &ready, POLL),
    );
    trace.event_state("sw.modify_only_event_state", &runtime, &source);
    trace.event_state("sw.modify_only_event_target", &runtime, &ready);
    runtime.set_event(&ready).expect("prepare semaphore target");
    trace.wait(
        "sw.modify_only_semaphore",
        runtime.signal_and_wait(&semaphore_modifier, &ready, POLL),
    );
    trace.semaphore_count("sw.modify_only_semaphore_count", &runtime, &units);
    trace.event_state("sw.modify_only_semaphore_target", &runtime, &ready);
    runtime
        .set_event(&ready)
        .expect("prepare query-only mutant target");
    trace.wait(
        "sw.query_only_mutant",
        runtime.signal_and_wait(&query_alias, &ready, POLL),
    );
    trace.mutant_count("sw.query_only_mutant_count", &runtime, &query_owned);
    trace.event_state("sw.query_only_mutant_target", &runtime, &ready);
    trace.wait(
        "sw.query_mutant_reacquire",
        runtime.wait(&query_owned, POLL),
    );
    trace.wait(
        "sw.query_mutant_timeout",
        runtime.signal_and_wait(&query_alias, &blocked, POLL),
    );
    trace.mutant_count("sw.query_mutant_timeout_count", &runtime, &query_owned);
    runtime
        .set_event(&ready)
        .expect("prepare synchronize-only mutant target");
    trace.wait(
        "sw.sync_only_mutant",
        runtime.signal_and_wait(&sync_alias, &ready, POLL),
    );
    trace.mutant_count("sw.sync_only_mutant_count", &runtime, &sync_owned);
    trace.event_state("sw.sync_only_mutant_target", &runtime, &ready);
    trace.wait("sw.sync_mutant_reacquire", runtime.wait(&sync_owned, POLL));
    trace.wait(
        "sw.sync_mutant_timeout",
        runtime.signal_and_wait(&sync_alias, &blocked, POLL),
    );
    trace.mutant_count("sw.sync_mutant_timeout_count", &runtime, &sync_owned);
    runtime
        .set_event(&ready)
        .expect("prepare unowned mutant target");
    trace.wait(
        "sw.unowned_permitted_mutant",
        runtime.signal_and_wait(&unowned, &ready, POLL),
    );
    trace.event_state("sw.unowned_permitted_mutant_target", &runtime, &ready);
    for handle in [
        &unowned,
        &sync_alias,
        &sync_owned,
        &query_alias,
        &query_owned,
        &semaphore_modifier,
        &units,
        &modifier,
        &source,
        &blocked,
        &ready,
    ] {
        runtime
            .close(handle)
            .expect("close signal-and-wait access handle");
    }
}

fn signal_wait_ownership(trace: &mut Trace) {
    let runtime = Runtime::new();
    let owned = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create caller-owned mutant");
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready nonowner target");
    let shared_runtime = runtime.clone();
    let worker_signal = owned.clone();
    let worker_wait = ready.clone();
    let worker =
        thread::spawn(move || shared_runtime.signal_and_wait(&worker_signal, &worker_wait, POLL));
    trace.wait(
        "sw.nonowner_mutant",
        worker.join().expect("join nonowner signal-and-wait thread"),
    );
    trace.mutant_count("sw.nonowner_mutant_count", &runtime, &owned);
    trace.event_state("sw.nonowner_mutant_target", &runtime, &ready);
    runtime.close(&ready).expect("close nonowner target");
    runtime.close(&owned).expect("close caller-owned mutant");
}

fn signal_wait_same_object(trace: &mut Trace) {
    let runtime = Runtime::new();
    let automatic = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create auto-reset event");
    let auto_alias = runtime
        .duplicate(&automatic, AccessMask::ALL)
        .expect("create auto-reset alias");
    let manual = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create manual-reset event");
    let manual_alias = runtime
        .duplicate(&manual, AccessMask::ALL)
        .expect("create manual-reset alias");
    let units = runtime
        .create_semaphore(0, 2, AccessMask::ALL)
        .expect("create semaphore");
    let units_alias = runtime
        .duplicate(&units, AccessMask::ALL)
        .expect("create semaphore alias");
    let full = runtime
        .create_semaphore(2, 2, AccessMask::ALL)
        .expect("create full semaphore");
    for (status_name, state_name, signal, wait) in [
        ("sw.same_auto", "sw.same_auto_state", &automatic, &automatic),
        (
            "sw.alias_auto",
            "sw.alias_auto_state",
            &auto_alias,
            &automatic,
        ),
        ("sw.same_manual", "sw.same_manual_state", &manual, &manual),
        (
            "sw.alias_manual",
            "sw.alias_manual_state",
            &manual_alias,
            &manual,
        ),
    ] {
        trace.wait(status_name, runtime.signal_and_wait(signal, wait, POLL));
        trace.event_state(state_name, &runtime, signal);
    }
    for (status_name, count_name, signal, wait) in [
        (
            "sw.same_semaphore",
            "sw.same_semaphore_count",
            &units,
            &units,
        ),
        (
            "sw.alias_semaphore",
            "sw.alias_semaphore_count",
            &units_alias,
            &units,
        ),
        (
            "sw.same_full_semaphore",
            "sw.same_full_semaphore_count",
            &full,
            &full,
        ),
    ] {
        trace.wait(status_name, runtime.signal_and_wait(signal, wait, POLL));
        trace.semaphore_count(count_name, &runtime, signal);
    }
    for handle in [
        &full,
        &units_alias,
        &units,
        &manual_alias,
        &manual,
        &auto_alias,
        &automatic,
    ] {
        runtime
            .close(handle)
            .expect("close same-object signal-and-wait handle");
    }
}

fn assert_command_success(command: &Command, output: &Output) {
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
}

fn checked_output(command: &mut Command) -> Output {
    let output = command.output().expect("launch bounded external command");
    assert_command_success(command, &output);
    output
}

// Native ABI assertions only: Runtime cannot represent process handles.
const NATIVE_ONLY_OBSERVATIONS: [&str; 3] = [
    "sw.native.process_signal_ready=c0000024",
    "sw.native.process_signal_invalid_wait=c0000024",
    "sw.native.process_signal_denied_wait=c0000024",
];

fn assert_native_only_observations(stderr: &[u8]) {
    let text = std::str::from_utf8(stderr).expect("native-only observations must be UTF-8");
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        NATIVE_ONLY_OBSERVATIONS,
        "native-only stderr must contain exactly the three unsupported-process signal observations; no Runtime equivalence is asserted for these rows"
    );
}

#[test]
fn native_only_scope_accepts_line_ending_differences() {
    let lf = format!("{}\n", NATIVE_ONLY_OBSERVATIONS.join("\n"));
    let crlf = lf.replace('\n', "\r\n");
    assert_native_only_observations(lf.as_bytes());
    assert_native_only_observations(crlf.as_bytes());
}

#[test]
fn native_only_scope_rejects_missing_duplicate_unknown_or_changed_rows() {
    let complete = format!("{}\n", NATIVE_ONLY_OBSERVATIONS.join("\n"));
    for invalid in [
        String::new(),
        NATIVE_ONLY_OBSERVATIONS[..2].join("\n"),
        format!("{complete}{}\n", NATIVE_ONLY_OBSERVATIONS[0]),
        format!("{complete}sw.native.unknown=c0000024\n"),
        format!("{complete}sw.event_ready=00000000\n"),
        format!("unexpected Wine diagnostic\n{complete}"),
        complete.replacen("c0000024", "00000000", 1),
        complete.replacen("process_signal_ready", "unknown", 1),
        NATIVE_ONLY_OBSERVATIONS
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
            .join("\n"),
    ] {
        assert!(
            std::panic::catch_unwind(|| assert_native_only_observations(invalid.as_bytes()))
                .is_err(),
            "the native-only scope must reject unexpected output: {invalid:?}"
        );
    }
    assert!(
        std::panic::catch_unwind(|| assert_native_only_observations(&[0xff])).is_err(),
        "invalid UTF-8 must not be silently replaced"
    );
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
    let mut native_command = wine_command(&prefix);
    native_command.arg(&executable);
    let native = native_command
        .output()
        .expect("launch bounded native synchronization probe");
    // Preserve failures and invalid UTF-8 too, before validating either stream.
    std::fs::write(artifacts.join("wine.stderr"), &native.stderr)
        .expect("retain raw native-only type observations and Wine diagnostics");
    std::fs::write(artifacts.join("wine.trace"), &native.stdout)
        .expect("retain the raw Wine observations");
    assert_command_success(&native_command, &native);
    assert_native_only_observations(&native.stderr);
    let live_trace =
        String::from_utf8(native.stdout).expect("native probe emits UTF-8 observations");
    let mut runtime_trace = Trace::default();
    wait_any_aliases(&mut runtime_trace);
    wait_all_aliases(&mut runtime_trace);
    semaphore_atomicity(&mut runtime_trace);
    event_shared_state(&mut runtime_trace);
    access_ordering(&mut runtime_trace);
    mutant_permissions(&mut runtime_trace);
    signal_wait_validation(&mut runtime_trace);
    signal_wait_effects(&mut runtime_trace);
    signal_wait_access_bits(&mut runtime_trace);
    signal_wait_ownership(&mut runtime_trace);
    signal_wait_same_object(&mut runtime_trace);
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
    eprintln!(
        "3 unsupported-process observations satisfy native ABI assertions only; they are not Rust runtime proof"
    );
}
