//! Concurrent COM reference-count behavior.

use std::collections::HashSet;

use mpf_dsquery::CommonQuery;

const THREADS: usize = 8;
const OPS_PER_THREAD: usize = 1000;

#[test]
fn concurrent_add_ref_returns_each_incremented_count_once() {
    let query = CommonQuery::new();
    let counts: Vec<u32> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..THREADS)
            .map(|_| {
                scope.spawn(|| {
                    (0..OPS_PER_THREAD)
                        .map(|_| query.add_ref())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("AddRef worker should complete"))
            .collect()
    });

    let total = THREADS * OPS_PER_THREAD;
    let distinct: HashSet<u32> = counts.iter().copied().collect();
    assert_eq!(counts.len(), total, "every AddRef should return a count");
    assert_eq!(
        distinct.len(),
        total,
        "atomic increments should not be lost"
    );
    assert_eq!(
        distinct.iter().min(),
        Some(&1),
        "first AddRef should return 1"
    );
    assert_eq!(
        distinct.iter().max(),
        Some(&u32::try_from(total).expect("test total fits in u32")),
        "last AddRef should return the final count"
    );

    let mut remaining = u32::MAX;
    for _ in 0..total {
        remaining = query.release();
    }
    assert_eq!(
        remaining, 0,
        "matching Release calls should return count to zero"
    );
}
