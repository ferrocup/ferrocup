//! The global allocator of the benchmarks. It passes each call on to the system's allocator, and
//! counts what the program asks for.
//!
//! This is the only `unsafe` code of the package. The trait of an allocator cannot be implemented
//! without it. The counters never decide what is done with memory: a pointer and a layout go through
//! as they came.
#![expect(
    unsafe_code,
    reason = "an allocator needs it, and the maintainer approved it for this file"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

#[global_allocator]
static ALLOCATOR: Counting = Counting::new();

/// The system's allocator, and what was asked of it.
struct Counting {
    allocations: AtomicUsize,
    allocated: AtomicUsize,
    live: AtomicUsize,
    most_live: AtomicUsize,
}

impl Counting {
    const fn new() -> Self {
        Self {
            allocations: AtomicUsize::new(0),
            allocated: AtomicUsize::new(0),
            live: AtomicUsize::new(0),
            most_live: AtomicUsize::new(0),
        }
    }

    /// Counts a block of `size` bytes, which takes the place of one of `old_size` bytes.
    ///
    /// Each addition wraps around, as an atomic one does, and never panics.
    fn count(&self, size: usize, old_size: usize) {
        self.allocations.fetch_add(1, Relaxed);
        self.allocated.fetch_add(size, Relaxed);
        if size >= old_size {
            let more = size - old_size;
            let live = self.live.fetch_add(more, Relaxed).wrapping_add(more);
            self.most_live.fetch_max(live, Relaxed);
        } else {
            self.live.fetch_sub(old_size - size, Relaxed);
        }
    }

    /// What `work` asks of this allocator.
    fn memory_of(&self, work: impl FnOnce()) -> Memory {
        let live = self.live.load(Relaxed);
        self.most_live.store(live, Relaxed);
        let allocations = self.allocations.load(Relaxed);
        let allocated = self.allocated.load(Relaxed);
        work();
        let since = |counter: &AtomicUsize, start| counter.load(Relaxed).wrapping_sub(start) as u64;
        Memory {
            allocations: since(&self.allocations, allocations),
            allocated_bytes: since(&self.allocated, allocated),
            peak_bytes: since(&self.most_live, live),
        }
    }
}

// SAFETY: each method gives the system's allocator exactly what the caller gave it, and gives back
// exactly what that returned, so the contract holds because the system's allocator keeps it. The
// counters are atomic numbers beside that. Counting neither panics nor allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc`, which is the same.
        let block = unsafe { System.alloc(layout) };
        if !block.is_null() {
            self.count(layout.size(), 0);
        }
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc_zeroed`, which is the same.
        let block = unsafe { System.alloc_zeroed(layout) };
        if !block.is_null() {
            self.count(layout.size(), 0);
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps the contract of `dealloc`, which is the same. The block came from
        // the system's allocator, as every block of this one does.
        unsafe { System.dealloc(block, layout) };
        self.live.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `realloc`, which is the same. The block came from
        // the system's allocator, as every block of this one does.
        let new_block = unsafe { System.realloc(block, layout, new_size) };
        // Where it fails, the old block is still live.
        if !new_block.is_null() {
            self.count(new_size, layout.size());
        }
        new_block
    }
}

/// What some work asked of the allocator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    /// How many blocks were allocated. A block that changes its size counts as one more.
    pub allocations: u64,
    /// How many bytes those blocks have together. A block that changes its size counts with all of
    /// its new size.
    pub allocated_bytes: u64,
    /// The most bytes that were live at once, beyond those that were live before the work.
    pub peak_bytes: u64,
}

/// Counts what `work` asks of the allocator, on every thread of the program.
///
/// One call waits for another, whose high mark it would take away. So `work` must not call this. Where
/// another thread allocates as the work starts or ends, a block of its may be counted or missed.
pub fn memory_of(work: impl FnOnce()) -> Memory {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    ALLOCATOR.memory_of(work)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An alignment that no allocator gives unasked, or hardly ever.
    const ALIGNMENT: usize = 4_096;

    fn layout(size: usize) -> Layout {
        assert!(size > 0);
        Layout::from_size_align(size, ALIGNMENT).unwrap()
    }

    /// A block of `size` bytes from an allocator that nothing else uses, so that its counts are known.
    struct Block<'a> {
        from: &'a Counting,
        start: *mut u8,
        layout: Layout,
    }

    impl<'a> Block<'a> {
        fn new(from: &'a Counting, size: usize) -> Self {
            let layout = layout(size);
            // SAFETY: the layout has a size, which is not zero.
            let start = unsafe { from.alloc(layout) };
            assert!(!start.is_null() && start.addr().is_multiple_of(ALIGNMENT));
            // SAFETY: the block has `size` bytes, and nothing else points to them.
            unsafe { start.write_bytes(7, size) };
            Self {
                from,
                start,
                layout,
            }
        }

        fn resize(&mut self, size: usize) {
            let kept = size.min(self.layout.size());
            let layout = layout(size);
            // SAFETY: the block is live and came from this allocator with this layout, and the new
            // size is not zero and is far below the greatest one.
            let start = unsafe { self.from.realloc(self.start, self.layout, size) };
            assert!(!start.is_null());
            (self.start, self.layout) = (start, layout);
            assert!(start.addr().is_multiple_of(ALIGNMENT));
            // SAFETY: the bytes that both sizes have were written, and are kept.
            let bytes = unsafe { std::slice::from_raw_parts(start, kept) };
            assert!(bytes.iter().all(|byte| *byte == 7));
            // SAFETY: the block has `size` bytes, and nothing else points to them.
            unsafe { start.write_bytes(7, size) };
        }
    }

    impl Drop for Block<'_> {
        fn drop(&mut self) {
            // SAFETY: the block is live and came from this allocator with this layout.
            unsafe { self.from.dealloc(self.start, self.layout) };
        }
    }

    fn memory(allocations: u64, allocated_bytes: u64, peak_bytes: u64) -> Memory {
        Memory {
            allocations,
            allocated_bytes,
            peak_bytes,
        }
    }

    #[test]
    fn blocks_that_are_live_together_make_the_peak() {
        let counting = Counting::new();
        let counted = counting.memory_of(|| {
            drop(Block::new(&counting, 100));
            let _one = Block::new(&counting, 30);
            let _two = Block::new(&counting, 40);
        });
        assert_eq!(counted, memory(3, 170, 100));
        let counted = counting.memory_of(|| {
            let _one = Block::new(&counting, 30);
            let _two = Block::new(&counting, 40);
        });
        assert_eq!(counted, memory(2, 70, 70));
        assert_eq!(counting.memory_of(|| ()), memory(0, 0, 0));
    }

    #[test]
    fn memory_from_before_the_work_is_not_counted() {
        let counting = Counting::new();
        let before = Block::new(&counting, 1_000);
        let after = counting.memory_of(|| drop(Block::new(&counting, 10)));
        assert_eq!(after, memory(1, 10, 10));
        // What the work frees takes no count below zero.
        assert_eq!(counting.memory_of(|| drop(before)), memory(0, 0, 0));
        assert_eq!(counting.live.load(Relaxed), 0);
    }

    #[test]
    fn a_block_that_changes_its_size_counts_with_its_new_size() {
        let counting = Counting::new();
        let counted = counting.memory_of(|| {
            let mut block = Block::new(&counting, 10);
            block.resize(50);
            block.resize(20);
            block.resize(20);
        });
        assert_eq!(counted, memory(4, 100, 50));
        assert_eq!(counting.live.load(Relaxed), 0);
    }

    #[test]
    fn a_block_of_zeros_is_one_and_is_counted() {
        let counting = Counting::new();
        // The system is likely to give one of these blocks again, which are not zeros.
        drop([(); 8].map(|()| Block::new(&counting, 64)));
        let counted = counting.memory_of(|| {
            // SAFETY: the layout has a size, which is not zero.
            let start = unsafe { counting.alloc_zeroed(layout(64)) };
            assert!(!start.is_null() && start.addr().is_multiple_of(ALIGNMENT));
            // SAFETY: the block has 64 bytes, all of them written with zeros.
            let bytes = unsafe { std::slice::from_raw_parts(start, 64) };
            assert_eq!(bytes, [0; 64]);
            // SAFETY: the block is live and came from this allocator with this layout.
            unsafe { counting.dealloc(start, layout(64)) };
        });
        assert_eq!(counted, memory(1, 64, 64));
        assert_eq!(counting.live.load(Relaxed), 0);
    }

    #[test]
    fn a_block_that_the_system_refuses_is_not_counted() {
        // No system has this much, and it is still a size that a layout may have.
        let too_much = isize::MAX as usize - ALIGNMENT;
        let counting = Counting::new();
        let block = Block::new(&counting, 10);
        let counted = counting.memory_of(|| {
            // SAFETY: the layout has a size, which is not zero.
            assert!(unsafe { counting.alloc(layout(too_much)) }.is_null());
            // SAFETY: the layout has a size, which is not zero.
            assert!(unsafe { counting.alloc_zeroed(layout(too_much)) }.is_null());
            // SAFETY: the block is live and came from this allocator with this layout, and the new
            // size is not zero and no more than a layout may have.
            let resized = unsafe { counting.realloc(block.start, block.layout, too_much) };
            assert!(resized.is_null());
        });
        assert_eq!(counted, memory(0, 0, 0));
        assert_eq!(counting.live.load(Relaxed), 10);
        drop(block);
    }

    #[test]
    fn every_thread_is_counted() {
        let counting = Counting::new();
        let counted = counting.memory_of(|| {
            std::thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| {
                        for _ in 0..100 {
                            drop(Block::new(&counting, 8));
                        }
                    });
                }
            });
        });
        assert_eq!((counted.allocations, counted.allocated_bytes), (400, 3_200));
        assert!((8..=32).contains(&counted.peak_bytes), "{counted:?}");
        assert_eq!(counting.live.load(Relaxed), 0);
    }

    #[test]
    fn the_program_uses_the_allocator() {
        // The other tests allocate too, so only the least is known.
        let counted = memory_of(|| drop(std::hint::black_box(vec![1_u8; 5_000])));
        assert!(counted.allocations >= 1 && counted.allocated_bytes >= 5_000);
    }
}
