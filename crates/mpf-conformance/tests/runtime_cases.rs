//! Runtime cases must be registered in the same table the no-argument CLI runs.
//! These checks exercise the production harness, not a separate synchronization model.

#![forbid(unsafe_code)]

use mpf_conformance::{cases, run};

#[test]
fn registered_runtime_cases_pass_through_the_production_harness() {
    let runtime_cases: Vec<_> = cases::all()
        .into_iter()
        .filter(|case| case.name.starts_with("ntdll!runtime "))
        .collect();
    let names: Vec<_> = runtime_cases.iter().map(|case| case.name).collect();
    assert_eq!(
        names,
        [
            "ntdll!runtime event duplicates/rights (host-only)",
            "ntdll!runtime semaphore acquire/release (host-only)",
            "ntdll!runtime atomic multiwait (host-only)",
            "ntdll!runtime cross-thread wake (host-only)",
        ],
        "the CLI's registry must include every bounded host-only runtime case exactly once"
    );
    assert_eq!(
        run(&runtime_cases),
        (4, 0),
        "every registered Runtime consumer must pass through the production harness"
    );
}
