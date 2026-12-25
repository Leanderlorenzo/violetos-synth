//! The memory for all that is small. The C library soon gives such memory back to the phone and asks
//! for it again, and each time costs the phone more than the memory is worth: to read one font, with
//! its 16 000 requests, took a third of a second. This one keeps what it once has.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Blocks have 16, 32, 64 ... bytes, up to 32 KB. Larger ones are the C library's.
const SIZES: usize = 12;
const SMALLEST: usize = 16;
const LARGEST: usize = SMALLEST << (SIZES - 1);
/// The C library is asked for so much at once.
const CHUNK: usize = 1 << 18;

pub struct Heap(Mutex<Blocks>);

struct Blocks {
    /// For each size those that were let go: each holds the address of the next one.
    free: [*mut u8; SIZES],
    /// What is left of the last chunk.
    rest: *mut u8,
    left: usize,
}

// Whoever uses the addresses holds the lock.
unsafe impl Send for Blocks {}

/// Which size of block a request gets, if it is a small one.
fn class(layout: Layout) -> Option<usize> {
    let size = layout.size().max(SMALLEST).next_power_of_two();
    (size <= LARGEST && layout.align() <= SMALLEST).then(|| (size / SMALLEST).ilog2() as usize)
}

impl Heap {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Heap {
        Heap(Mutex::new(Blocks { free: [null_mut(); SIZES], rest: null_mut(), left: 0 }))
    }

    fn blocks(&self) -> MutexGuard<'_, Blocks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class(layout) else { return System.alloc(layout) };
        let mut blocks = self.blocks();
        let block = blocks.free[class];
        if !block.is_null() {
            blocks.free[class] = *block.cast();
            return block;
        }
        let size = SMALLEST << class;
        if blocks.left < size {
            let chunk = System.alloc(Layout::from_size_align_unchecked(CHUNK, SMALLEST));
            if chunk.is_null() {
                return chunk;
            }
            (blocks.rest, blocks.left) = (chunk, CHUNK);
        }
        blocks.left -= size;
        let after = blocks.rest.add(size);
        std::mem::replace(&mut blocks.rest, after)
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some(class) = class(layout) else { return System.dealloc(block, layout) };
        let mut blocks = self.blocks();
        *block.cast() = blocks.free[class];
        blocks.free[class] = block;
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, layout.align());
        match (class(layout), class(new)) {
            (None, None) => return System.realloc(block, layout, size),
            (old, new) if old == new => return block,
            _ => {}
        }
        let to = self.alloc(new);
        if !to.is_null() {
            block.copy_to_nonoverlapping(to, layout.size().min(size));
            self.dealloc(block, layout);
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of `size` bytes that all hold `mark`.
    struct Block(*mut u8, Layout, u8);

    impl Block {
        fn new(heap: &Heap, size: usize, align: usize, mark: u8) -> Block {
            let layout = Layout::from_size_align(size, align).unwrap();
            let at = unsafe { heap.alloc(layout) };
            assert!(!at.is_null() && at.addr().is_multiple_of(align));
            unsafe { at.write_bytes(mark, size) };
            Block(at, layout, mark)
        }
        fn check(&self, size: usize) {
            let bytes = unsafe { std::slice::from_raw_parts(self.0, size) };
            assert!(bytes.iter().all(|&byte| byte == self.2), "{size} bytes of {:?}", self.1);
        }
        fn resize(&mut self, heap: &Heap, size: usize) {
            let kept = size.min(self.1.size());
            self.0 = unsafe { heap.realloc(self.0, self.1, size) };
            self.check(kept);
            self.1 = Layout::from_size_align(size, self.1.align()).unwrap();
            unsafe { self.0.write_bytes(self.2, size) };
        }
        fn free(self, heap: &Heap) {
            self.check(self.1.size());
            unsafe { heap.dealloc(self.0, self.1) };
        }
    }

    #[test]
    fn no_block_touches_another() {
        let heap = Heap::new();
        std::thread::scope(|scope| {
            for thread in 0..4u32 {
                let heap = &heap;
                scope.spawn(move || {
                    let mut random = thread + 1;
                    let mut below = |n: usize| {
                        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (random >> 8) as usize % n
                    };
                    let mut blocks: Vec<Block> = Vec::new();
                    for n in 0..20_000 {
                        let most = 2 << below(17);
                        let size = 1 + below(most);
                        if blocks.len() < 50 {
                            blocks.push(Block::new(heap, size, 1 << below(7), n as u8));
                        } else if below(2) == 0 {
                            let n = below(blocks.len());
                            blocks[n].resize(heap, size);
                        } else {
                            blocks.swap_remove(below(50)).free(heap);
                        }
                    }
                    blocks.into_iter().for_each(|block| block.free(heap));
                });
            }
        });
    }

    #[test]
    fn what_was_let_go_is_used_again() {
        let heap = Heap::new();
        let block = Block::new(&heap, 100, 8, 1);
        let at = block.0;
        block.free(&heap);
        let mut block = Block::new(&heap, 65, 8, 2);
        assert_eq!(block.0, at);
        block.resize(&heap, 128);
        assert_eq!(block.0, at);
        block.resize(&heap, 129);
        assert_ne!(block.0, at);
    }
}
