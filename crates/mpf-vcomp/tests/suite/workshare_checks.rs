//! The outcomes of `test_vcomp_single_begin` and `test_vcomp_sections_init` in Wine's
//! `dlls/vcomp/tests/vcomp.c`, modelled sequentially. Each team member calls the entry point in
//! turn, which gives the same winners and section claims as the threaded test.

use mpf_vcomp::workshare::{
    sections_init, sections_next, single_begin, WorkshareTask, WorkshareThread,
};

fn team(size: usize) -> Vec<WorkshareThread> {
    (0..size).map(|_| WorkshareThread::default()).collect()
}

#[test]
fn single_is_won_by_exactly_one_thread_per_construct() {
    for size in 1..=4 {
        let mut members = team(size);
        let mut task = WorkshareTask::default();
        for construct in 0..3 {
            let winners: usize = members
                .iter_mut()
                .map(|member| usize::from(single_begin(member, &mut task)))
                .sum();
            assert_eq!(winners, 1, "team of {size}, construct {construct}");
        }
    }
}

#[test]
fn sections_are_claimed_once_each_across_the_team() {
    for size in 1..=4 {
        let mut members = team(size);
        let mut task = WorkshareTask::default();
        for member in members.iter_mut() {
            sections_init(member, &mut task, 3);
        }

        let mut claimed = Vec::new();
        let mut progressed = true;
        while progressed {
            progressed = false;
            for member in &members {
                let index = sections_next(member, &mut task);
                if index != -1 {
                    claimed.push(index);
                    progressed = true;
                }
            }
        }

        claimed.sort_unstable();
        assert_eq!(claimed, [0, 1, 2], "team of {size}");
    }
}

#[test]
fn a_thread_outside_the_published_construct_gets_no_section() {
    let mut member = WorkshareThread::default();
    let mut task = WorkshareTask::default();
    let mut other = WorkshareThread::default();
    sections_init(&mut member, &mut task, 2);
    assert_eq!(sections_next(&other, &mut task), -1);
    assert_eq!(sections_next(&member, &mut task), 0);
    assert_eq!(sections_next(&member, &mut task), 1);
    assert_eq!(sections_next(&member, &mut task), -1);
    other.section = 0;
    assert_eq!(sections_next(&other, &mut task), -1);
}
