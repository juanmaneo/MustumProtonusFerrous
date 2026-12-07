//! Per-thread and per-team OpenMP state of Wine's `main.c`: `vcomp_thread_data`, `vcomp_team_data`
//! and the state transitions of `_vcomp_fork` and `_vcomp_barrier`.
//!
//! The fork does not spawn threads. It computes the team and the flags each member starts with,
//! and the caller runs the members. Wine's worker threads and condition variables are not
//! modelled.

use std::num::NonZeroU32;

use crate::runtime::{team_size_request, Runtime};

/// The per-thread fields `vcomp_thread_data` keeps for one OpenMP thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThreadState {
    thread_num: u32,
    parallel: bool,
    fork_threads: u32,
}

impl ThreadState {
    /// The state of the initial thread, which has never forked.
    pub fn initial() -> Self {
        Self::default()
    }

    /// `omp_get_thread_num` and `_vcomp_get_thread_num`.
    pub fn thread_num(&self) -> u32 {
        self.thread_num
    }

    /// `omp_in_parallel`: whether this thread is inside a region that forked a team.
    pub fn in_parallel(&self) -> bool {
        self.parallel
    }

    /// `_vcomp_master_begin`: only thread 0 of a team runs the `master` construct.
    pub fn master_begin(&self) -> bool {
        self.thread_num == 0
    }

    /// `_vcomp_set_num_threads`: records the team size for the next fork from this thread. A
    /// value below 1 is ignored.
    pub fn set_num_threads(&mut self, value: i32) {
        if let Some(count) = team_size_request(value) {
            self.fork_threads = count.get();
        }
    }
}

/// The team-wide barrier state of `vcomp_team_data`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Team {
    num_threads: NonZeroU32,
    barrier: u32,
    barrier_count: u32,
}

/// The outcome of one thread's arrival at a barrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barrier {
    /// This thread was the last to arrive and released the team.
    Released,
    /// This thread must wait until the barrier generation differs from `generation`.
    Waiting {
        /// The generation the thread arrived in.
        generation: u32,
    },
}

impl Team {
    /// A team of `num_threads` members with its barrier at generation 0.
    pub fn new(num_threads: NonZeroU32) -> Self {
        Self {
            num_threads,
            barrier: 0,
            barrier_count: 0,
        }
    }

    /// `num_threads` of `vcomp_team_data`.
    pub fn num_threads(&self) -> NonZeroU32 {
        self.num_threads
    }

    /// `_vcomp_barrier` for one arrival. The C counter wraps as an unsigned value.
    pub fn arrive(&mut self) -> Barrier {
        self.barrier_count = self.barrier_count.wrapping_add(1);
        if self.barrier_count >= self.num_threads.get() {
            self.barrier = self.barrier.wrapping_add(1);
            self.barrier_count = 0;
            Barrier::Released
        } else {
            Barrier::Waiting {
                generation: self.barrier,
            }
        }
    }

    /// Whether a thread that arrived in `generation` may leave the barrier.
    pub fn released(&self, generation: u32) -> bool {
        self.barrier != generation
    }
}

/// `omp_get_num_threads`: the size of the team a thread is in, or 1 outside any fork.
pub fn num_threads(team: Option<&Team>) -> u32 {
    team.map_or(1, |team| team.num_threads().get())
}

/// The result of `_vcomp_fork`: the team that runs the body and whether its members are in a
/// parallel region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fork {
    team: Team,
    parallel: bool,
}

impl Fork {
    /// The team the body runs in.
    pub fn team(&self) -> &Team {
        &self.team
    }

    /// The team the body runs in, for barrier arrivals.
    pub fn team_mut(&mut self) -> &mut Team {
        &mut self.team
    }

    /// Whether the members of this team are in a parallel region.
    pub fn parallel(&self) -> bool {
        self.parallel
    }

    /// The state each member of the team starts with, in thread-number order.
    pub fn members(&self) -> impl Iterator<Item = ThreadState> + '_ {
        (0..self.team.num_threads().get()).map(move |thread_num| ThreadState {
            thread_num,
            parallel: self.parallel,
            fork_threads: 0,
        })
    }
}

/// `_vcomp_fork` without the thread spawn. `prev` is the forking thread's state. The
/// `fork_threads` value it holds is consumed here, as the C code clears it once the body
/// returns.
pub fn fork(runtime: &Runtime, prev: &mut ThreadState, if_val: bool) -> Fork {
    let forks = if_val && !(prev.parallel && !runtime.nested());
    let requested = if forks {
        NonZeroU32::new(prev.fork_threads).unwrap_or(runtime.num_threads())
    } else {
        NonZeroU32::MIN
    };
    let parallel = forks || prev.parallel;
    prev.fork_threads = 0;
    Fork {
        team: Team::new(requested),
        parallel,
    }
}
