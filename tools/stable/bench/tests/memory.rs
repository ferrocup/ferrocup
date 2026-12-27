//! That the harness counts the memory of an iteration. The allocator counts every thread, so this is
//! the one test of its program: another beside it would be counted too.

use std::cell::Cell;
use std::hint::black_box;
use std::time::Duration;

use ferrocup_tool_bench::harness::{Benchmark, Plan, Prepared, Work, measure};
use ferrocup_tool_bench::record::Fingerprint;

/// Far more than the test runner allocates or frees meanwhile.
const BLOCK: usize = 10_000_000;

/// Work that allocates three blocks, one after the other, and leaves nothing behind.
struct ThreeBlocks;

impl Work for ThreeBlocks {
    fn iterate(&mut self) {
        for _ in 0..3 {
            drop(black_box(vec![1_u8; BLOCK]));
        }
    }
}

#[test]
fn the_memory_of_one_iteration_is_recorded() {
    let benchmark = Benchmark {
        name: "stage/input".into(),
        prepare: Box::new(|| {
            Ok(Prepared {
                input: Fingerprint::of(["ab"]),
                counts: vec![("tokens", 3)],
                work: Box::new(ThreeBlocks),
            })
        }),
    };
    let plan = Plan {
        warm_up: Duration::from_nanos(1),
        samples: 1,
        sample: Duration::from_nanos(1),
    };
    // A clock that moves by itself each time it is read, so that no real time is in the test.
    let reads = Cell::new(0);
    let now = || Duration::from_nanos(reads.replace(reads.get() + 1));
    let counts = measure(&benchmark, plan, now).unwrap().counts;
    let [tokens, allocations, allocated, peak] = &counts[..] else {
        panic!("{counts:?}");
    };
    let (block, tenth) = (BLOCK as u64, BLOCK as u64 / 10);
    assert_eq!(tokens, &("tokens".to_owned(), 3));
    assert_eq!(allocations.0, "allocations");
    assert!((3..tenth).contains(&allocations.1), "{counts:?}");
    assert_eq!(allocated.0, "allocated-bytes");
    assert!(allocated.1.abs_diff(3 * block) < tenth, "{counts:?}");
    assert_eq!(peak.0, "peak-bytes");
    assert!(peak.1.abs_diff(block) < tenth, "{counts:?}");
}
