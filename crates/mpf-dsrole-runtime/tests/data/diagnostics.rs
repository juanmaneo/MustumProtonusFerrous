//! Strict diagnostic oracle, using the standalone probes' module-local IAT hooks.
use super::*;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    debug: &'static str,
    fixme: bool,
    trace: bool,
    conversion: bool,
    flags: u8,
    free_first: bool,
}
const CASES: [Case; 6] = [
    Case {
        name: "disabled",
        debug: "-all",
        fixme: false,
        trace: false,
        conversion: false,
        flags: 0,
        free_first: false,
    },
    Case {
        name: "fixme",
        debug: "-all,fixme+dsrole",
        fixme: true,
        trace: false,
        conversion: false,
        flags: 1,
        free_first: false,
    },
    Case {
        name: "trace",
        debug: "-all,trace+dsrole",
        fixme: false,
        trace: true,
        conversion: true,
        flags: 8,
        free_first: false,
    },
    // Wine retains INIT (raw ff): TRACE's argument is evaluated before the
    // backend suppresses the message. Effective TRACE_ON would be the wrong oracle.
    Case {
        name: "dynamic-no-trace",
        debug: "-all,+dsrole,trace-dsrole",
        fixme: true,
        trace: false,
        conversion: true,
        flags: 255,
        free_first: false,
    },
    Case {
        name: "dynamic-no-fixme",
        debug: "-all,+dsrole,fixme-dsrole",
        fixme: false,
        trace: true,
        conversion: true,
        flags: 255,
        free_first: false,
    },
    Case {
        name: "disabled-free-first",
        debug: "-all",
        fixme: false,
        trace: false,
        conversion: false,
        flags: 0,
        free_first: true,
    },
];

fn expected_observations(case: Case) -> String {
    let mut out = String::from("channel-initial=ff\n");
    if case.free_first {
        out.push_str("prime calls=0 error=13579bdf flags=00 events=F\n");
    }
    for i in 0..2 {
        let (calls, status, events) = if case.conversion {
            (i + 1, "c0000022", "OT")
        } else {
            (0, "c0000001", "O")
        };
        out.push_str(&format!("failure={i} result=14 null=1 calls={calls} status={status} error=13579bdf flags={:02x} events={events}\n", case.flags));
    }
    let calls = if case.conversion { 2 } else { 0 };
    out.push_str(&format!(
        "free calls={calls} error=13579bdf flags={:02x} events=F\n",
        case.flags
    ));
    for i in 0..3 {
        out.push_str(&format!(
            "invalid={i} result=87 calls={calls} error=13579bdf flags={:02x} events=-\n",
            case.flags
        ));
    }
    out.push_str("hooks-restored unload=ok\n");
    out
}
fn pointer(target: Target, value: u64) -> String {
    format!(
        "{value:0width$X}",
        width = if target == Target::X64 { 16 } else { 8 }
    )
}
fn expected_messages(case: Case, target: Target, output: &str) -> String {
    let server = pointer(target, 0x1234abcd);
    let null = pointer(target, 0);
    let mut out = String::new();
    for _ in 0..2 {
        if case.fixme {
            out.push_str(&format!(
                "fixme:dsrole:DsRoleGetPrimaryDomainInformation ({server}, 1, {output}) stub\n"
            ));
        }
        if case.trace {
            // The logged number is converted Win32 ERROR_ACCESS_DENIED, not NTSTATUS.
            out.push_str("trace:dsrole:DsRoleGetPrimaryDomainInformation LsaOpenPolicyFailed with NT status 5\n");
        }
    }
    if case.trace {
        out.push_str(&format!("trace:dsrole:DsRoleFreeMemory ({null})\n"));
    }
    if case.fixme {
        for (server, level) in [(&server, -2147483648i32), (&server, -1), (&null, 3)] {
            out.push_str(&format!(
                "fixme:dsrole:DsRoleGetPrimaryDomainInformation ({server}, {level}, {null}) stub\n"
            ));
        }
    }
    out
}
fn verify_observations(trace: &str, case: Case) -> Result<()> {
    if trace != expected_observations(case) {
        return Err(format!(
            "{}: diagnostic observations differ from strict expectations",
            case.name
        ));
    }
    Ok(())
}
fn output_pointer(stderr: &str, target: Target) -> Result<&str> {
    let values: Vec<_> = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("diagnostic-output: "))
        .collect();
    let width = if target == Target::X64 { 16 } else { 8 };
    if values.len() != 1
        || values[0].len() != width
        || !values[0]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        || values[0].bytes().all(|b| b == b'0')
    {
        return Err("missing/ambiguous/noncanonical output pointer metadata".into());
    }
    Ok(values[0])
}
fn messages(stderr: &str) -> Result<String> {
    let mut out = String::new();
    for record in stderr.split_inclusive('\n') {
        let line = record
            .strip_suffix('\n')
            .ok_or("unterminated diagnostic stderr line")?;
        // Probe metadata may use CRLF; loaded() and output_pointer() check it separately.
        if line.starts_with("loaded module: ") || line.starts_with("diagnostic-output: ") {
            continue;
        }
        if line.ends_with('\r') {
            return Err("diagnostic line ending must be LF, not CRLF".into());
        }
        if let Some((prefix, message)) = line.split_once(":dsrole:") {
            let (thread, class) = prefix
                .rsplit_once(':')
                .ok_or("missing diagnostic thread prefix")?;
            if thread.is_empty()
                || !thread
                    .split(':')
                    .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()))
                || !["fixme", "trace", "warn", "err"].contains(&class)
            {
                return Err(format!("malformed diagnostic header: {line}"));
            }
            out.push_str(&format!("{class}:dsrole:{message}\n"));
        } else {
            return Err(format!("unrecognized diagnostic stderr: {line}"));
        }
    }
    Ok(out)
}
fn verify_messages(stderr: &str, case: Case, target: Target) -> Result<String> {
    let output = output_pointer(stderr, target)?;
    let actual = messages(stderr)?;
    if actual != expected_messages(case, target, output) {
        return Err(format!(
            "{}: exact diagnostic messages/order/silence mismatch",
            case.name
        ));
    }
    // Only the independently reported stack address and Wine thread prefix vary.
    Ok(actual.replace(output, "<out>"))
}
const FAULT_TRACE: &str = concat!(
    "seh-control caller-catch-finally-stack-guards=ok\n",
    "get site=1 events=H output=1 caller-catch-finally-stack-guards=ok\n",
    "get site=2 events=HP output=1 caller-catch-finally-stack-guards=ok\n",
    "get site=3 events=HPOT output=1 caller-catch-finally-stack-guards=ok\n",
    "free site=1 events=H output=1 caller-catch-finally-stack-guards=ok\n",
    "free site=2 events=HP output=1 caller-catch-finally-stack-guards=ok\n",
    "hooks-restored unload=ok\n",
);
fn verify_faults(stdout: &str, stderr: &str) -> Result<()> {
    if stdout != FAULT_TRACE
        || !messages(stderr)?.is_empty()
        || stderr.contains("caller SEH failure:")
    {
        return Err("native helper exception trace differs from strict expectations".into());
    }
    Ok(())
}

pub(super) fn compile(root: &Path, work: &Path, target: Target) -> Result<()> {
    for (source, name) in [
        ("diagnostics-probe.c", "diagnostics"),
        ("diagnostics-fault.c", "diagnostics-fault"),
    ] {
        let mut c = bounded(root, work, OsStr::new(target.gcc()), "30s");
        c.args([
            "-std=c11",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
            "-Wno-cast-function-type",
        ])
        .arg(
            root.join("crates/mpf-dsrole-runtime/tests/data")
                .join(source),
        );
        if name == "diagnostics-fault" {
            c.arg(work.join("seh.o"));
            if target == Target::X86 {
                c.arg(work.join("libseh-handler.a"));
            }
        }
        checked(
            c.arg("-o").arg(work.join(format!("{name}.exe"))),
            work,
            &format!("compile-{name}"),
        )?;
        audit_pe(&work.join(format!("{name}.exe")), target)?;
        checked(
            bounded(root, work, OsStr::new(target.objdump()), "10s")
                .arg("-p")
                .arg(work.join(format!("{name}.exe"))),
            work,
            &format!("{name}-pe"),
        )?;
        no_import(&text(&work.join(format!("{name}-pe.stdout")))?)?;
    }
    Ok(())
}
pub(super) fn run(
    s: &Session<'_>,
    artifacts: &Path,
    wine: &OsStr,
    dll: &str,
    target: Target,
) -> Result<Vec<String>> {
    let mut traces = Vec::new();
    for case in CASES {
        let label = format!("diagnostics-{}", case.name);
        write_new(
            &s.work.join(format!("{label}.expected.trace")),
            expected_observations(case),
        )
        .map_err(|e| e.to_string())?;
        write_new(
            &s.work.join(format!("{label}.expected.messages")),
            expected_messages(case, target, "<out>"),
        )
        .map_err(|e| e.to_string())?;
        checked(
            s.command(wine, "90s")
                .env("WINEDEBUG", case.debug)
                .arg(artifacts.join("diagnostics.exe"))
                .arg(dll)
                .arg(if case.free_first {
                    "free-first"
                } else {
                    "normal"
                }),
            &s.work,
            &label,
        )?;
        let stdout = text(&s.work.join(format!("{label}.stdout")))?;
        let stderr = fs::read_to_string(s.work.join(format!("{label}.stderr")))
            .map_err(|e| e.to_string())?;
        loaded(&stderr, dll)?;
        verify_observations(&stdout, case)?;
        let normalized = verify_messages(&stderr, case, target)?;
        write_new(&s.work.join(format!("{label}.messages")), &normalized)
            .map_err(|e| e.to_string())?;
        traces.push(stdout + &normalized);
    }
    if s.native {
        write_new(
            &s.work.join("diagnostics-fault.expected.trace"),
            FAULT_TRACE,
        )
        .map_err(|e| e.to_string())?;
        checked(
            s.command(wine, "90s")
                .arg(artifacts.join("diagnostics-fault.exe"))
                .arg(dll),
            &s.work,
            "diagnostics-fault",
        )?;
        let stdout = text(&s.work.join("diagnostics-fault.stdout"))?;
        let stderr = fs::read_to_string(s.work.join("diagnostics-fault.stderr"))
            .map_err(|e| e.to_string())?;
        loaded(&stderr, dll)?;
        verify_faults(&stdout, &stderr)?;
    }
    Ok(traces)
}

#[test]
#[ignore = "requires explicit opt-in, pinned Wine 11.22, bwrap, MinGW and native DLL builder"]
fn native_dsrole_diagnostics_match_wine_builtin() -> Result<()> {
    run_native_dsrole_oracle(true)
}

#[test]
fn observations_reject_status_error_count_order_and_partial_traces() {
    for case in CASES {
        let good = expected_observations(case);
        verify_observations(&good, case).unwrap();
        for (from, to) in [
            ("channel-initial=ff", "channel-initial=00"),
            ("result=14", "result=5"),
            ("null=1", "null=0"),
            ("error=13579bdf", "error=00000005"),
            ("flags=00", "flags=ff"),
            ("flags=01", "flags=00"),
            ("flags=08", "flags=00"),
            ("flags=ff", "flags=08"),
            ("calls=0", "calls=1"),
            ("calls=1", "calls=0"),
            ("calls=2", "calls=1"),
            ("events=OT", "events=TO"),
            ("events=O\n", "events=OT\n"),
            ("status=c0000022", "status=c0000001"),
            ("status=c0000001", "status=c0000022"),
        ] {
            if good.contains(from) {
                assert!(
                    verify_observations(&good.replace(from, to), case).is_err(),
                    "{}: {from}",
                    case.name
                );
            }
        }
        for line in good.split_inclusive('\n') {
            assert!(verify_observations(&good.replacen(line, "", 1), case).is_err());
        }
        assert!(verify_observations(good.trim_end(), case).is_err());
        assert!(verify_observations(&(good + "extra\n"), case).is_err());
    }
    let dynamic = expected_observations(CASES[3]);
    assert!(dynamic.contains("calls=1 status=c0000022 error=13579bdf flags=ff events=OT\n"));
    assert!(!CASES[3].trace);
    assert!(expected_observations(CASES[5])
        .contains("prime calls=0 error=13579bdf flags=00 events=F\n"));
}
fn synthetic_stderr(case: Case, target: Target) -> String {
    let output = pointer(target, 0xabcd1234);
    let mut stderr = format!("diagnostic-output: {output}\n");
    for line in expected_messages(case, target, &output).lines() {
        stderr.push_str(&format!("00a4:{line}\n"));
    }
    stderr
}
#[test]
fn exact_messages_and_silence_reject_mutations() {
    for target in [Target::X64, Target::X86] {
        for case in CASES {
            let good = synthetic_stderr(case, target);
            verify_messages(&good, case, target).unwrap();
            assert!(verify_messages(
                &(good.clone() + "00a4:trace:dsrole:unexpected\n"),
                case,
                target
            )
            .is_err());
            for line in good.lines().filter(|l| l.contains(":dsrole:")) {
                assert!(
                    verify_messages(&good.replace(&format!("{line}\n"), ""), case, target).is_err()
                );
                assert!(verify_messages(&(good.clone() + line + "\n"), case, target).is_err());
            }
            for (from, to) in [
                ("NT status 5", "NT status c0000022"),
                ("NT status 5", "NT status 00000005"),
                ("1234ABCD", "1234abcd"),
                ("-2147483648", "2147483648"),
                (", -1,", ", 4294967295,"),
                ("stub", "Stub"),
                ("trace:dsrole:", "fixme:dsrole:"),
                ("fixme:dsrole:", "warn:dsrole:"),
            ] {
                if good.contains(from) {
                    assert!(
                        verify_messages(&good.replace(from, to), case, target).is_err(),
                        "{}: {from}",
                        case.name
                    );
                }
            }
            let mut lines: Vec<_> = good.lines().collect();
            if lines.len() > 3 {
                lines.swap(1, 3);
                assert!(verify_messages(&(lines.join("\n") + "\n"), case, target).is_err());
            }
        }
        assert_eq!(
            expected_messages(CASES[1], target, "<out>").lines().count(),
            5
        );
        assert_eq!(
            expected_messages(CASES[2], target, "<out>").lines().count(),
            3
        );
        assert!(!expected_messages(CASES[3], target, "<out>").contains("trace:"));
        assert!(expected_messages(CASES[0], target, "<out>").is_empty());
        assert!(expected_messages(CASES[5], target, "<out>").is_empty());
    }
}
#[test]
fn unprefixed_bodies_are_not_silence() {
    for target in [Target::X64, Target::X86] {
        let null = pointer(target, 0);
        for body in [
            "LsaOpenPolicyFailed with NT status 5\n".to_owned(),
            format!("({null}, 1, {null}) stub\n"),
            format!("({null})\n"),
            "unexpected stderr\n".to_owned(),
        ] {
            for case in CASES {
                let stderr = synthetic_stderr(case, target) + &body;
                assert!(
                    verify_messages(&stderr, case, target).is_err(),
                    "{}: accepted unprefixed body {body:?}",
                    case.name
                );
            }
            assert!(verify_faults(FAULT_TRACE, &body).is_err());
        }
    }
}
#[test]
fn diagnostic_final_newline_is_required() {
    for target in [Target::X64, Target::X86] {
        for case in CASES.into_iter().filter(|case| case.fixme || case.trace) {
            let good = synthetic_stderr(case, target);
            let truncated = good.strip_suffix('\n').unwrap();
            for stderr in [truncated.to_owned(), format!("{truncated}\r")] {
                assert!(
                    verify_messages(&stderr, case, target).is_err(),
                    "{}: accepted unterminated diagnostic",
                    case.name
                );
            }
        }
    }
}
#[test]
fn diagnostic_line_endings_are_exact_lf() {
    for target in [Target::X64, Target::X86] {
        for case in CASES.into_iter().filter(|case| case.fixme || case.trace) {
            let good = synthetic_stderr(case, target).replacen('\n', "\r\n", 1);
            verify_messages(&good, case, target).unwrap();
            for diagnostic in good
                .split_inclusive('\n')
                .filter(|l| l.contains(":dsrole:"))
            {
                let stderr = good.replacen(diagnostic, &diagnostic.replace('\n', "\r\n"), 1);
                assert!(
                    verify_messages(&stderr, case, target).is_err(),
                    "{}: accepted CRLF diagnostic {diagnostic:?}",
                    case.name
                );
            }
        }
    }
}
#[test]
fn genuine_probe_metadata_is_not_diagnostic_output() {
    for (target, builtin) in [
        (Target::X64, "C:\\windows\\system32\\dsrole.dll"),
        (Target::X86, "C:\\windows\\syswow64\\dsrole.dll"),
    ] {
        for dll in [builtin, "Z:\\repo\\target\\candidate\\dsrole.dll"] {
            let metadata = format!("loaded module: {dll}\r\n");
            loaded(&metadata, dll).unwrap();
            verify_faults(FAULT_TRACE, &metadata).unwrap();
            for case in CASES {
                // The C probe's metadata is CRLF; Wine's diagnostics are LF.
                let stderr =
                    metadata.clone() + &synthetic_stderr(case, target).replacen('\n', "\r\n", 1);
                assert_eq!(
                    verify_messages(&stderr, case, target).unwrap(),
                    expected_messages(case, target, "<out>")
                );
            }
        }
    }
}
#[test]
fn pointer_metadata_and_headers_fail_closed() {
    for target in [Target::X64, Target::X86] {
        let good = synthetic_stderr(CASES[1], target);
        for bad in [
            String::new(),
            good.replace("diagnostic-output: ", "wrong: "),
            good.clone() + &format!("diagnostic-output: {}\n", pointer(target, 1)),
            good.replace(&pointer(target, 0xabcd1234), &pointer(target, 0)),
            good.replace("ABCD1234", "abcd1234"),
            good.replace(
                &format!(", {}) stub", pointer(target, 0xabcd1234)),
                &format!(", {}) stub", pointer(target, 0xabcd1235)),
            ),
            good.replace("00a4:fixme:", "nonsense:fixme:"),
        ] {
            assert!(verify_messages(&bad, CASES[1], target).is_err());
        }
        let other = if target == Target::X64 {
            Target::X86
        } else {
            Target::X64
        };
        assert!(verify_messages(&good, CASES[1], other).is_err());
    }
}
#[test]
fn helper_exception_trace_rejects_missing_wrong_or_reordered_cases() {
    verify_faults(FAULT_TRACE, "").unwrap();
    for line in FAULT_TRACE.split_inclusive('\n') {
        assert!(verify_faults(&FAULT_TRACE.replace(line, ""), "").is_err());
    }
    for (from, to) in [
        ("HPOT", "HPTO"),
        ("output=1", "output=0"),
        ("site=3", "site=2"),
        ("guards=ok", "guards=bad"),
    ] {
        assert!(verify_faults(&FAULT_TRACE.replace(from, to), "").is_err());
    }
    assert!(verify_faults(FAULT_TRACE, "caller SEH failure: unwind\n").is_err());
    assert!(verify_faults(FAULT_TRACE, "00a4:trace:dsrole:unexpected\n").is_err());
    assert!(verify_faults(&(FAULT_TRACE.to_owned() + "extra\n"), "").is_err());
}
