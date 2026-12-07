//! Process-wide OpenMP state of Wine's `main.c`: the processor count, the team-size defaults and
//! the `omp_get_wtime` and `omp_get_wtick` clocks.

use std::num::NonZeroU32;

/// The `vcomp_num_procs`, `vcomp_max_threads`, `vcomp_num_threads` and `vcomp_nested_fork`
/// globals. `DllMain` sets the three counts to `dwNumberOfProcessors` and leaves nesting off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    num_procs: NonZeroU32,
    max_threads: NonZeroU32,
    num_threads: NonZeroU32,
    nested: bool,
}

impl Runtime {
    /// The state `DllMain` sets up for a process with `num_procs` processors.
    pub fn new(num_procs: NonZeroU32) -> Self {
        Self {
            num_procs,
            max_threads: num_procs,
            num_threads: num_procs,
            nested: false,
        }
    }

    /// `omp_get_num_procs`.
    pub fn num_procs(&self) -> NonZeroU32 {
        self.num_procs
    }

    /// `omp_get_max_threads`.
    pub fn max_threads(&self) -> NonZeroU32 {
        self.max_threads
    }

    /// The team size of a fork that does not set one per thread.
    pub fn num_threads(&self) -> NonZeroU32 {
        self.num_threads
    }

    /// Whether a fork inside a parallel region may create a team (`omp_set_nested`).
    pub fn nested(&self) -> bool {
        self.nested
    }

    /// `omp_set_nested`: any nonzero value enables nesting.
    pub fn set_nested(&mut self, nested: bool) {
        self.nested = nested;
    }

    /// `omp_set_num_threads`: a value below 1 is ignored, as the C code ignores it.
    pub fn set_num_threads(&mut self, value: i32) {
        if let Some(count) = team_size_request(value) {
            self.num_threads = count;
        }
    }
}

/// The team size a `omp_set_num_threads` or `_vcomp_set_num_threads` call asks for. Only values
/// of 1 or more are applied; anything else is ignored.
pub(crate) fn team_size_request(value: i32) -> Option<NonZeroU32> {
    u32::try_from(value).ok().and_then(NonZeroU32::new)
}

/// `omp_get_wtime`: seconds from the millisecond tick count, which `GetTickCount` supplies.
pub fn wtime(tick_count_ms: u32) -> f64 {
    f64::from(tick_count_ms) / 1000.0
}

/// `omp_get_wtick`: the clock resolution in seconds. `increment` is the time-adjustment
/// increment in 100-nanosecond units, or `None` when `GetSystemTimeAdjustment` fails, in which
/// case the C code reports one millisecond.
pub fn wtick(increment: Option<u32>) -> f64 {
    match increment {
        Some(units) => f64::from(units) / 10_000_000.0,
        None => 1.0 / 1000.0,
    }
}
