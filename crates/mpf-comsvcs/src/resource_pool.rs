//! The expiry sweep of `purge_expired_resources` from `main.c`, without the thread, locks or
//! driver calls.

/// A pooled resource as the sweep sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PooledResource<R> {
    pub resid: R,
    /// Seconds the resource may stay idle. Zero means it never expires.
    pub ttl_secs: u32,
    /// When the resource was last freed, in milliseconds. `None` while it is in use.
    pub freed_at_ms: Option<u64>,
}

/// Destroys every idle resource whose TTL has run out at `now_ms`, and returns their ids in
/// pool order.
///
/// The sweep walks the pool from the front and stops at the first resource in use, as the C
/// loop does, so resources behind it are kept even if they have expired. A resource expires
/// when `freed_at_ms + ttl_secs * 1000 <= now_ms`. The C code marks "in use" with timestamp 0,
/// which this port keeps as a separate `None` so that a resource freed at time 0 is idle.
pub fn purge_expired<R>(pool: &mut Vec<PooledResource<R>>, now_ms: u64) -> Vec<R> {
    let mut destroyed = Vec::new();
    let mut index = 0;
    while let Some(res) = pool.get(index) {
        let Some(freed_at_ms) = res.freed_at_ms else {
            break;
        };
        if has_expired(res.ttl_secs, freed_at_ms, now_ms) {
            destroyed.push(pool.remove(index).resid);
        } else {
            index += 1;
        }
    }
    destroyed
}

fn has_expired(ttl_secs: u32, freed_at_ms: u64, now_ms: u64) -> bool {
    if ttl_secs == 0 {
        return false;
    }
    freed_at_ms.saturating_add(u64::from(ttl_secs) * 1000) <= now_ms
}
