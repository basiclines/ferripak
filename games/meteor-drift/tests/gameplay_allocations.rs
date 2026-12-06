use meteor_drift::gameplay::rules;
use meteor_drift::gameplay::{GameState, InputFrame};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;

thread_local! {
    static ALLOCATION_COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATION_COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCATION_COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn repeated_active_ticks_do_not_allocate_snapshot_or_event_storage() {
    let mut state = GameState::default();
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    ALLOCATION_COUNT.with(|count| count.set(0));

    let mut allocations_by_tick = [0; 120];
    for allocation_count in &mut allocations_by_tick {
        let before = ALLOCATION_COUNT.with(Cell::get);
        std::hint::black_box(rules::step(&mut state, InputFrame::default()));
        *allocation_count = ALLOCATION_COUNT.with(Cell::get) - before;
    }

    let total = ALLOCATION_COUNT.with(Cell::get);
    assert_eq!(
        total, 0,
        "allocation counts by tick: {allocations_by_tick:?}"
    );
}
