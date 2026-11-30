use mpf_comsvcs::resource_pool::{purge_expired, PooledResource};

fn idle(resid: u32, ttl_secs: u32, freed_at_ms: u64) -> PooledResource<u32> {
    PooledResource {
        resid,
        ttl_secs,
        freed_at_ms: Some(freed_at_ms),
    }
}

fn in_use(resid: u32, ttl_secs: u32) -> PooledResource<u32> {
    PooledResource {
        resid,
        ttl_secs,
        freed_at_ms: None,
    }
}

#[test]
fn expired_idle_resource_is_destroyed_and_removed() {
    let mut pool = vec![idle(7, 10, 1_000)];
    let destroyed = purge_expired(&mut pool, 11_000);
    assert_eq!(
        destroyed,
        [7],
        "an expired idle resource should be destroyed"
    );
    assert!(
        pool.is_empty(),
        "a destroyed resource should leave the pool"
    );
}

#[test]
fn unexpired_idle_resource_is_kept() {
    let mut pool = vec![idle(7, 10, 1_000)];
    let destroyed = purge_expired(&mut pool, 10_999);
    assert!(
        destroyed.is_empty(),
        "a resource 1 ms before expiry should survive"
    );
    assert_eq!(pool, [idle(7, 10, 1_000)]);
}

#[test]
fn resource_expires_exactly_at_freed_plus_ttl() {
    let mut pool = vec![idle(7, 10, 1_000)];
    let destroyed = purge_expired(&mut pool, 11_000);
    assert_eq!(
        destroyed,
        [7],
        "expiry is inclusive: freed_at + ttl * 1000 == now"
    );
}

#[test]
fn zero_ttl_never_expires() {
    let mut pool = vec![idle(7, 0, 0)];
    let destroyed = purge_expired(&mut pool, u64::MAX);
    assert!(destroyed.is_empty(), "a zero TTL should mean no expiry");
    assert_eq!(pool.len(), 1);
}

#[test]
fn in_use_resource_is_never_destroyed() {
    let mut pool = vec![in_use(7, 1)];
    let destroyed = purge_expired(&mut pool, u64::MAX);
    assert!(
        destroyed.is_empty(),
        "a resource in use should not be destroyed"
    );
    assert_eq!(pool, [in_use(7, 1)]);
}

#[test]
fn in_use_resource_stops_the_sweep() {
    let mut pool = vec![idle(1, 1, 0), in_use(2, 1), idle(3, 1, 0)];
    let destroyed = purge_expired(&mut pool, 5_000);
    assert_eq!(
        destroyed,
        [1],
        "the sweep should stop at the first resource in use, so 3 must survive"
    );
    assert_eq!(pool, [in_use(2, 1), idle(3, 1, 0)]);
}

#[test]
fn destroyed_ids_keep_pool_order_and_survivors_keep_their_place() {
    let mut pool = vec![idle(1, 5, 0), idle(2, 100, 0), idle(3, 5, 0), idle(4, 5, 0)];
    let destroyed = purge_expired(&mut pool, 5_000);
    assert_eq!(destroyed, [1, 3, 4]);
    assert_eq!(pool, [idle(2, 100, 0)]);
}

#[test]
fn maximum_ttl_does_not_overflow() {
    let mut pool = vec![idle(7, u32::MAX, 1_000)];
    let destroyed = purge_expired(&mut pool, 1_000_000_000_000);
    assert!(
        destroyed.is_empty(),
        "u32::MAX seconds is about 4.3e12 ms, so the resource should not expire yet"
    );
    assert_eq!(pool.len(), 1);
}
