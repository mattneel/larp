//! A bounded, lock-free ring of recent events for crash reports.
//!
//! The ring is always compiled, but costs nothing until a caller records:
//! one `fetch_add` and one store on the recording path, and no allocation
//! until [`snapshot`] builds the report. The crash log appends the snapshot
//! (`larp_loader::log_crashes_to`), so a failure carries the last events
//! without a tracing subscriber, a profiler, or a background thread.
//!
//! Entries are `(kind, value)`: the kind names the event ([`name`]) and the
//! value is the small number that event is about (a hash prefix, a status),
//! not a pointer or anything that would keep memory alive.

use std::sync::atomic::{AtomicU64, Ordering};

/// Entries kept; older entries are overwritten. A power of two.
pub const DEPTH: usize = 256;

const _: () = assert!(DEPTH.is_power_of_two());

/// A shader container missed the translation cache; the value is the first
/// 32 bits of its BLAKE3 (the prefix the logs print).
pub const SHADER_CACHE_MISS: u16 = 1;

/// The name of `kind` for the crash log.
pub fn name(kind: u16) -> &'static str {
    match kind {
        SHADER_CACHE_MISS => "shader-cache-miss",
        _ => "unknown",
    }
}

static SLOTS: [AtomicU64; DEPTH] = [const { AtomicU64::new(0) }; DEPTH];
static WRITES: AtomicU64 = AtomicU64::new(0);

/// Records one event; never allocates, never blocks.
#[inline]
pub fn record(kind: u16, value: u32) {
    record_into(&SLOTS, &WRITES, kind, value);
}

/// The last [`DEPTH`] events, oldest first. Allocates only for the result.
pub fn snapshot() -> Vec<(u16, u32)> {
    snapshot_from(&SLOTS, &WRITES)
}

#[inline]
fn record_into(slots: &[AtomicU64; DEPTH], writes: &AtomicU64, kind: u16, value: u32) {
    let packed = (u64::from(kind) << 32) | u64::from(value);
    let index = writes.fetch_add(1, Ordering::Relaxed);
    slots[(index as usize) & (DEPTH - 1)].store(packed, Ordering::Release);
}

fn snapshot_from(slots: &[AtomicU64; DEPTH], writes: &AtomicU64) -> Vec<(u16, u32)> {
    let writes = writes.load(Ordering::Acquire);
    let count = writes.min(DEPTH as u64) as usize;
    let start = writes - count as u64;
    (0..count)
        .map(|i| {
            let packed = slots[((start + i as u64) as usize) & (DEPTH - 1)].load(Ordering::Acquire);
            ((packed >> 32) as u16, packed as u32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zeroed() -> ([AtomicU64; DEPTH], AtomicU64) {
        ([const { AtomicU64::new(0) }; DEPTH], AtomicU64::new(0))
    }

    #[test]
    fn snapshot_is_empty_before_any_event() {
        let (slots, writes) = zeroed();
        assert!(snapshot_from(&slots, &writes).is_empty());
    }

    #[test]
    fn snapshot_keeps_order_and_values() {
        let (slots, writes) = zeroed();
        record_into(&slots, &writes, 7, 0x1111);
        record_into(&slots, &writes, 9, 0x2222);
        record_into(&slots, &writes, 7, u32::MAX);
        assert_eq!(
            snapshot_from(&slots, &writes),
            [(7, 0x1111), (9, 0x2222), (7, u32::MAX)]
        );
    }

    #[test]
    fn snapshot_wraps_to_the_last_entries_oldest_first() {
        let (slots, writes) = zeroed();
        for i in 0..DEPTH + 2 {
            record_into(&slots, &writes, 1, i as u32);
        }
        let got = snapshot_from(&slots, &writes);
        assert_eq!(got.len(), DEPTH);
        assert_eq!(got[0], (1, 2));
        assert_eq!(got[DEPTH - 1], (1, (DEPTH + 1) as u32));
    }

    #[test]
    fn kinds_have_names() {
        assert_eq!(name(SHADER_CACHE_MISS), "shader-cache-miss");
        assert_eq!(name(0), "unknown");
        assert_eq!(name(u16::MAX), "unknown");
    }
}
