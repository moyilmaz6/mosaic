#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Peak;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        MOST.fetch_max(now, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let now = NOW.fetch_add(size, Ordering::Relaxed) + size;
        MOST.fetch_max(now, Ordering::Relaxed);
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static PEAK: Peak = Peak;

fn with_size(mut png: Vec<u8>, width: u32, height: u32) -> Vec<u8> {
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    png
}

fn peak_while(decode: impl FnOnce() -> bool) -> (bool, usize) {
    let before = NOW.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let refused = decode();
    (refused, MOST.load(Ordering::Relaxed) - before)
}

// kiln_png reads PNG bytes from outside: a hostile file is refused without taking more memory than its header allows.
#[test]
fn hostile_png_is_refused_in_bounded_memory() {
    let surplus = with_size(
        kiln_png::encode(256, 65_536, &vec![0; 256 * 65_536 * 4]),
        256,
        256,
    );
    let (refused, peak) = peak_while(|| kiln_png::decode(&surplus, 256).is_err());
    assert!(refused, "a body past the header's size is read");
    assert!(peak < 4 << 20, "{peak} bytes taken for a 256 by 256 image");

    let huge = with_size(kiln_png::encode(1, 1, &[0; 4]), 16_384, 16_384);
    let (refused, peak) = peak_while(|| kiln_png::decode(&huge, 256).is_err());
    assert!(refused, "a 16,384-square header is read");
    assert!(peak < 4 << 20, "{peak} bytes taken for a tiny body");
}
