//! The board's global allocator, for a compiler: general-purpose (Vec grows
//! and shrinks, things are freed in any order) and able to give memory back
//! to the kernel, so that the ATRANS block can shrink (docs/atrans.md: the
//! block gives back its top when 64 KiB and a quarter of it are free; mmap
//! pages come from the lowest free run, which keeps the top free).
//!
//! - **Small blocks** (up to 2032 bytes, alignment up to 8) come from
//!   chunks, one size class per chunk, with a free list in each chunk. A
//!   chunk is 4 KiB, and the classes above 384 bytes are the largest that
//!   fit 9, 8, 7, 6, 5, 4, 3 and 2 blocks in one: most classes have only a
//!   few blocks live, and each keeps a partly used chunk mapped, so small
//!   chunks waste less (a replay of the board compiles' allocations: 16 to
//!   76 KiB less at their peaks than 8 and 16 KiB chunks above 512). A
//!   chunk whose blocks are all free is unmapped, unless it is the last one
//!   of its class and fewer than MAX_SPARE such empty chunks are kept (so
//!   that a loop that allocates and frees one block doesn't map and unmap
//!   a chunk each time).
//! - **Large blocks** are their own anonymous mappings, rounded to pages,
//!   and are unmapped when freed. The compiler's arenas (plan 4.1: reset
//!   after each body) take their chunks from here, so a reset arena goes
//!   straight back to the kernel. There is no `mremap` on nommu, so a
//!   large realloc that changes the page count copies.
//!
//! One thread only. A chunk is found from an address through a sorted
//! table of chunk addresses (a 4 MiB block holds at most 1024 chunks).

use crate::arm;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr::null_mut;

const PAGE: usize = 4096;
const HEADER: usize = 32;
const MAX_TABLE: usize = 1024;
/// Empty chunks kept mapped, at most
const MAX_SPARE: usize = 4;
/// Size classes in bytes, multiples of 8. Up to 25% waste per block to
/// 384; above, n blocks of a 4 KiB chunk (after its header) for n = 9..2.
const CLASSES: [u16; 23] = [
    8, 16, 24, 32, 40, 48, 64, 80, 96, 128, 160, 192, 256, 320, 384, 448, 504, 576, 672, 808, 1016,
    1352, 2032,
];
const NCLASS: usize = CLASSES.len();
const MAX_SMALL: usize = 2032;

/// At the start of every chunk.
#[repr(C)]
struct Chunk {
    /// The class's list of chunks with room
    next: *mut Chunk,
    prev: *mut Chunk,
    /// Freed blocks, linked through their first word
    free: *mut usize,
    /// Offset of the never-used tail
    bump: u32,
    live: u32,
    class: u16,
    listed: u16,
}

struct State {
    avail: [*mut Chunk; NCLASS],
    chunks_in_class: [u16; NCLASS],
    table: [usize; MAX_TABLE],
    ntable: usize,
    /// Empty chunks kept, at most MAX_SPARE
    spare: usize,
    /// Bytes mapped now and at most, chunks and large blocks together
    mapped: usize,
    peak: usize,
    /// The size of the last mapping the kernel refused, until one succeeds
    /// (G230: the panic it leads to is an out-of-memory error)
    failed: usize,
}

pub struct Heap(UnsafeCell<State>);

// tinyrust is single-threaded
unsafe impl Sync for Heap {}

#[global_allocator]
static HEAP: Heap = Heap(UnsafeCell::new(State {
    avail: [null_mut(); NCLASS],
    chunks_in_class: [0; NCLASS],
    table: [0; MAX_TABLE],
    ntable: 0,
    spare: 0,
    mapped: 0,
    peak: 0,
    failed: 0,
}));

fn pages(n: usize) -> usize {
    (n + PAGE - 1) & !(PAGE - 1)
}

/// The chunk size of class `c`: a page, for every class.
fn chunk_size(_c: usize) -> usize {
    PAGE
}

fn class_of(size: usize) -> usize {
    let mut c = 0;
    while (CLASSES[c] as usize) < size {
        c += 1;
    }
    c
}

/// Bytes mapped now, and the most ever mapped.
pub fn stats() -> (usize, usize) {
    let s = unsafe { &*HEAP.0.get() };
    (s.mapped, s.peak)
}

/// The size of the mapping the kernel last refused, 0 when the last one
/// succeeded.
pub fn failed() -> usize {
    unsafe { (*HEAP.0.get()).failed }
}

impl State {
    fn count(&mut self, delta: isize) {
        self.mapped = (self.mapped as isize + delta) as usize;
        if self.mapped > self.peak {
            self.peak = self.mapped;
        }
    }

    fn map(&mut self, len: usize) -> *mut u8 {
        match arm::mmap(len) {
            Ok(p) => {
                self.failed = 0;
                self.count(len as isize);
                p
            }
            Err(_) => {
                self.failed = len;
                null_mut()
            }
        }
    }

    fn unmap(&mut self, p: *mut u8, len: usize) {
        arm::munmap(p, len);
        self.count(-(len as isize));
    }

    /// The table position of the first chunk at or above `addr`.
    fn find(&self, addr: usize) -> usize {
        let (mut lo, mut hi) = (0, self.ntable);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.table[mid] < addr {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn chunk_of(&self, p: *mut u8) -> *mut Chunk {
        let a = p as usize;
        let i = self.find(a + 1); // first chunk above a
        if i > 0 {
            let base = self.table[i - 1];
            if a < base + chunk_size(unsafe { (*(base as *const Chunk)).class } as usize) {
                return base as *mut Chunk;
            }
        }
        null_mut()
    }

    unsafe fn link(&mut self, ch: *mut Chunk) {
        unsafe {
            let c = (*ch).class as usize;
            (*ch).prev = null_mut();
            (*ch).next = self.avail[c];
            if !self.avail[c].is_null() {
                (*self.avail[c]).prev = ch;
            }
            self.avail[c] = ch;
            (*ch).listed = 1;
        }
    }

    unsafe fn unlink(&mut self, ch: *mut Chunk) {
        unsafe {
            let c = (*ch).class as usize;
            if (*ch).prev.is_null() {
                self.avail[c] = (*ch).next;
            } else {
                (*(*ch).prev).next = (*ch).next;
            }
            if !(*ch).next.is_null() {
                (*(*ch).next).prev = (*ch).prev;
            }
            (*ch).listed = 0;
        }
    }

    unsafe fn new_chunk(&mut self, c: usize) -> *mut Chunk {
        if self.ntable == MAX_TABLE {
            return null_mut();
        }
        let p = self.map(chunk_size(c)) as *mut Chunk;
        if p.is_null() {
            return null_mut();
        }
        unsafe {
            p.write(Chunk {
                next: null_mut(),
                prev: null_mut(),
                free: null_mut(),
                bump: HEADER as u32,
                live: 0,
                class: c as u16,
                listed: 0,
            });
            let i = self.find(p as usize);
            let mut j = self.ntable;
            while j > i {
                self.table[j] = self.table[j - 1];
                j -= 1;
            }
            self.table[i] = p as usize;
            self.ntable += 1;
            self.chunks_in_class[c] += 1;
            self.link(p);
        }
        p
    }

    unsafe fn alloc_small(&mut self, c: usize) -> *mut u8 {
        unsafe {
            let mut ch = self.avail[c];
            if ch.is_null() {
                ch = self.new_chunk(c);
                if ch.is_null() {
                    return null_mut();
                }
            } else if (*ch).live == 0 {
                // an empty chunk that was kept: in use again
                self.spare -= 1;
            }
            let size = CLASSES[c] as u32;
            let p = if !(*ch).free.is_null() {
                let b = (*ch).free;
                (*ch).free = *b as *mut usize;
                b as *mut u8
            } else {
                let b = (ch as *mut u8).add((*ch).bump as usize);
                (*ch).bump += size;
                b
            };
            (*ch).live += 1;
            if (*ch).free.is_null() && (*ch).bump as usize + size as usize > chunk_size(c) {
                self.unlink(ch);
            }
            p
        }
    }

    unsafe fn free_small(&mut self, ch: *mut Chunk, p: *mut u8) {
        unsafe {
            let b = p as *mut usize;
            *b = (*ch).free as usize;
            (*ch).free = b;
            (*ch).live -= 1;
            if (*ch).listed == 0 {
                self.link(ch);
            }
            let c = (*ch).class as usize;
            if (*ch).live != 0 {
                return;
            }
            if self.chunks_in_class[c] == 1 && self.spare < MAX_SPARE {
                self.spare += 1;
            } else {
                self.unlink(ch);
                let i = self.find(ch as usize);
                for j in i..self.ntable - 1 {
                    self.table[j] = self.table[j + 1];
                }
                self.ntable -= 1;
                self.chunks_in_class[c] -= 1;
                self.unmap(ch as *mut u8, chunk_size(c));
            }
        }
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let s = unsafe { &mut *self.0.get() };
        let size = layout.size().max(1);
        if size <= MAX_SMALL && layout.align() <= 8 {
            let p = unsafe { s.alloc_small(class_of(size)) };
            if !p.is_null() {
                return p;
            }
        }
        if layout.align() > PAGE {
            return null_mut();
        }
        // page-aligned, so any alignment up to a page is met
        s.map(pages(size))
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let s = unsafe { &mut *self.0.get() };
        let ch = s.chunk_of(p);
        if ch.is_null() {
            s.unmap(p, pages(layout.size().max(1)));
        } else {
            unsafe { s.free_small(ch, p) };
        }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let s = unsafe { &mut *self.0.get() };
        let old = layout.size().max(1);
        let new = new_size.max(1);
        let ch = s.chunk_of(p);
        let in_place = if ch.is_null() {
            pages(new) == pages(old)
        } else {
            new <= MAX_SMALL && class_of(new) == unsafe { (*ch).class } as usize
        };
        if in_place {
            return p;
        }
        let Ok(nl) = Layout::from_size_align(new_size, layout.align()) else {
            return null_mut();
        };
        unsafe {
            let q = self.alloc(nl);
            if !q.is_null() {
                core::ptr::copy_nonoverlapping(p, q, old.min(new));
                self.dealloc(p, layout);
            }
            q
        }
    }
}
