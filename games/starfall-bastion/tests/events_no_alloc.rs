use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use starfall_bastion::gameplay::bot::QaBot;
use starfall_bastion::gameplay::rules::{
    GameEventKind, GameEvents, InputFrame, MAX_GAME_EVENTS_PER_TICK, advance_into,
};
use starfall_bastion::gameplay::{GameSnapshot, GameState};

struct CountingAllocator;

thread_local! {
    static TRACK_ALLOCATIONS: Cell<bool> = const { Cell::new(false) };
}

static ALLOCATION_COUNT: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_allocation();
        unsafe { System.realloc(pointer, layout, size) }
    }
}

fn count_allocation() {
    if TRACK_ALLOCATIONS.try_with(Cell::get).unwrap_or(false) {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn reusable_events_preserve_order_and_simulation_does_not_allocate() {
    let mut snapshot = GameSnapshot::default();
    let mut events = GameEvents::default();
    assert_eq!(events.capacity(), MAX_GAME_EVENTS_PER_TICK);

    advance_into(
        &mut snapshot,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
        &mut events,
    );
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        [GameEventKind::Started, GameEventKind::WaveStarted]
    );

    advance_into(
        &mut snapshot,
        InputFrame {
            fire: true,
            phase_toggle: true,
            ..InputFrame::default()
        },
        &mut events,
    );
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        [
            GameEventKind::TickAdvanced,
            GameEventKind::PhaseChanged,
            GameEventKind::ShotFired
        ]
    );

    let mut snapshot = GameSnapshot::default();
    let mut bot = QaBot::default();
    TRACK_ALLOCATIONS.with(|tracking| tracking.set(false));
    let before = ALLOCATION_COUNT.load(Ordering::Relaxed);
    TRACK_ALLOCATIONS.with(|tracking| tracking.set(true));
    let mut largest_event_count = 0;
    for _ in 0..1_800 {
        let input = bot.next_input(&snapshot);
        advance_into(&mut snapshot, input, &mut events);
        largest_event_count = largest_event_count.max(events.len());
    }
    TRACK_ALLOCATIONS.with(|tracking| tracking.set(false));

    assert_eq!(ALLOCATION_COUNT.load(Ordering::Relaxed), before);
    assert!(largest_event_count <= MAX_GAME_EVENTS_PER_TICK);
    assert!(snapshot.tick >= 1_799);
    assert_ne!(snapshot.state, GameState::Title);
}
