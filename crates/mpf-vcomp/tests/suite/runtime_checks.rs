//! The team-size, nesting and barrier scenarios of `test_omp_get_num_threads` and the thread
//! helpers in Wine's `dlls/vcomp/tests/vcomp.c`, applied to `mpf_vcomp::{runtime, thread}`.

use std::num::NonZeroU32;

use mpf_vcomp::runtime::{wtick, wtime, Runtime};
use mpf_vcomp::thread::{fork, num_threads, Barrier, ThreadState};

fn nz(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test literals are nonzero")
}

#[test]
fn dll_main_sets_every_count_to_the_processor_count() {
    let runtime = Runtime::new(nz(8));
    assert_eq!(runtime.num_procs().get(), 8);
    assert_eq!(runtime.max_threads().get(), 8);
    assert_eq!(runtime.num_threads().get(), 8);
    assert!(!runtime.nested());
}

#[test]
fn set_num_threads_ignores_values_below_one() {
    let mut runtime = Runtime::new(nz(4));
    runtime.set_num_threads(0);
    runtime.set_num_threads(-3);
    assert_eq!(runtime.num_threads().get(), 4);
    runtime.set_num_threads(2);
    assert_eq!(runtime.num_threads().get(), 2);
}

#[test]
fn team_size_follows_the_requests_in_wine_order() {
    let mut runtime = Runtime::new(nz(4));
    let mut master = ThreadState::initial();

    runtime.set_num_threads(1);
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        1
    );
    runtime.set_num_threads(2);
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        2
    );
    runtime.set_num_threads(4);
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        4
    );

    master.set_num_threads(8);
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        8
    );
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        4
    );

    master.set_num_threads(0);
    runtime.set_num_threads(0);
    assert_eq!(
        num_threads(Some(fork(&runtime, &mut master, true).team())),
        4
    );
}

#[test]
fn outside_a_fork_the_team_has_one_thread() {
    assert_eq!(num_threads(None), 1);
}

#[test]
fn a_false_if_clause_forks_a_team_of_one() {
    let runtime = Runtime::new(nz(4));
    let mut master = ThreadState::initial();
    let forked = fork(&runtime, &mut master, false);
    assert_eq!(num_threads(Some(forked.team())), 1);
    assert!(!forked.parallel());
}

#[test]
fn nested_fork_inside_a_parallel_region_collapses_to_one_unless_nested() {
    let mut runtime = Runtime::new(nz(4));
    let mut master = ThreadState::initial();
    let outer = fork(&runtime, &mut master, true);
    assert!(outer.parallel());

    let mut member = outer.members().nth(1).unwrap_or(ThreadState::initial());
    assert!(member.in_parallel());
    let collapsed = fork(&runtime, &mut member, true);
    assert_eq!(num_threads(Some(collapsed.team())), 1);
    assert!(collapsed.parallel());

    runtime.set_nested(true);
    let nested = fork(&runtime, &mut member, true);
    assert_eq!(num_threads(Some(nested.team())), 4);
}

#[test]
fn team_members_are_numbered_from_zero_and_master_runs_master() {
    let runtime = Runtime::new(nz(3));
    let mut master = ThreadState::initial();
    assert!(master.master_begin());
    assert_eq!(master.thread_num(), 0);
    assert!(!master.in_parallel());

    let forked = fork(&runtime, &mut master, true);
    let members: Vec<ThreadState> = forked.members().collect();
    let numbers: Vec<u32> = members.iter().map(ThreadState::thread_num).collect();
    assert_eq!(numbers, [0, 1, 2]);
    let masters: Vec<bool> = members.iter().map(ThreadState::master_begin).collect();
    assert_eq!(masters, [true, false, false]);
    assert!(members.iter().all(ThreadState::in_parallel));
}

#[test]
fn barrier_releases_on_the_last_arrival_and_advances_the_generation() {
    let runtime = Runtime::new(nz(3));
    let mut master = ThreadState::initial();
    let mut forked = fork(&runtime, &mut master, true);
    let team = forked.team_mut();

    assert_eq!(team.arrive(), Barrier::Waiting { generation: 0 });
    assert_eq!(team.arrive(), Barrier::Waiting { generation: 0 });
    assert!(!team.released(0));
    assert_eq!(team.arrive(), Barrier::Released);
    assert!(team.released(0));

    assert_eq!(team.arrive(), Barrier::Waiting { generation: 1 });
}

#[test]
fn single_thread_team_releases_on_every_arrival() {
    let runtime = Runtime::new(nz(4));
    let mut master = ThreadState::initial();
    let mut forked = fork(&runtime, &mut master, false);
    assert_eq!(forked.team_mut().arrive(), Barrier::Released);
    assert_eq!(forked.team_mut().arrive(), Barrier::Released);
}

#[test]
fn wtime_and_wtick_convert_their_clocks() {
    assert_eq!(wtime(1500), 1.5);
    assert_eq!(wtime(0), 0.0);
    assert_eq!(wtick(Some(156_250)), 0.015_625);
    assert_eq!(wtick(None), 0.001);
}
