//! Memory-model behavior tests (VM-SPEC §8 scenarios).

use mtsc_mem::{Arena, ArenaPool, HandleTable, MemError, RegionId};

#[test]
fn arena_bump_and_o1_reset() {
    let mut a = Arena::with_capacity(64);
    let p0 = a.alloc(8, 8).unwrap();
    let p1 = a.alloc(8, 8).unwrap();
    assert_eq!(p0, 0);
    assert_eq!(p1, 8);
    assert_eq!(a.used(), 16);
    a.reset();
    assert_eq!(a.used(), 0); // whole-region reclaim
    assert_eq!(a.generation(), 1); // reset bumps generation
}

#[test]
fn arena_exhaustion_is_catchable_not_panic() {
    let mut a = Arena::with_capacity(16);
    assert!(a.alloc(16, 1).is_ok());
    assert_eq!(a.alloc(1, 1), Err(MemError::OutOfMemory)); // graceful error
}

#[test]
fn block_scope_marks_reclaim_per_iteration() {
    // Models `while(true){ let x = {}; }`: each iteration allocates then resets
    // to the entry mark, so live memory stays bounded (VM-SPEC §8.3).
    let mut a = Arena::with_capacity(128);
    let outer = a.mark();
    for _ in 0..1000 {
        let iter_mark = a.mark();
        let _x = a.alloc(16, 8).unwrap();
        a.reset_to(iter_mark); // LEAVE_SCOPE
    }
    assert_eq!(a.used(), outer); // O(1) live memory across 1000 iterations
}

#[test]
fn stale_handle_after_region_reset_traps() {
    // VM-SPEC §8.4 scenario: a handle into a reset region fails validation.
    let mut t: HandleTable<u32> = HandleTable::new(64, 2);
    let frame = RegionId(0);
    let h = t.alloc(frame, 42).unwrap();
    assert_eq!(*t.get(h).unwrap(), 42);
    t.reset_region(frame); // RETURN reclaims the frame region
    assert_eq!(t.get(h), Err(MemError::StaleHandle)); // deterministic trap
}

#[test]
fn handle_table_full_is_catchable() {
    let mut t: HandleTable<u8> = HandleTable::new(2, 1);
    let r = RegionId(0);
    assert!(t.alloc(r, 1).is_ok());
    assert!(t.alloc(r, 2).is_ok());
    assert_eq!(t.alloc(r, 3), Err(MemError::HandleTableFull));
}

#[test]
fn other_region_survives_reset() {
    let mut t: HandleTable<u32> = HandleTable::new(64, 2);
    let frame = RegionId(0);
    let heap = RegionId(1);
    let escaping = t.alloc(heap, 7).unwrap();
    let local = t.alloc(frame, 8).unwrap();
    t.reset_region(frame);
    assert_eq!(t.get(local), Err(MemError::StaleHandle));
    assert_eq!(*t.get(escaping).unwrap(), 7); // heap object outlives the frame
}

#[test]
fn arena_pool_acquire_release() {
    let mut pool = ArenaPool::new(2, 32);
    assert_eq!(pool.available(), 2);
    let a = pool.acquire().unwrap();
    let b = pool.acquire().unwrap();
    assert!(pool.acquire().is_err()); // bounded pool, catchable
    pool.release(a);
    pool.release(b);
    assert_eq!(pool.available(), 2);
}
