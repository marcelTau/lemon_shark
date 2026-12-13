use super::*;
use crate::{klog::stack_string::StackString, riscv::sstatus};
use core::arch::asm;
use core::fmt::Write;

const CAPACITY: usize = LogEventsRingBuffer::RING_BUFFER_SIZE;

fn event(id: usize) -> LogEvent {
    let mut msg = StackString::new();
    write!(msg, "{id}").unwrap();
    LogEvent::new(msg)
}

fn assert_next(id: usize) {
    assert_eq!(pop().unwrap().as_bytes(), event(id).as_bytes());
}

#[test_case]
fn full_queue_drains_in_fifo_order() {
    assert!(pop().is_none());
    let before = with_events(|q| q.overwritten);
    for id in 0..CAPACITY {
        push(event(id));
    }
    assert_eq!(with_events(|q| q.overwritten), before);
    for id in 0..CAPACITY {
        assert_next(id);
    }
    assert!(pop().is_none());
}

#[test_case]
fn wraparound_discards_only_the_oldest_records() {
    let before = with_events(|q| q.overwritten);
    for id in 0..CAPACITY {
        push(event(id));
    }
    let first = pop().unwrap();
    for id in 1..7 {
        assert_next(id);
    }
    let total = 3 * CAPACITY + 5;
    for id in CAPACITY..total {
        push(event(id));
    }
    // Reusing the original slot must not change the record being sent.
    assert_eq!(first.as_bytes(), b"0");
    assert_eq!(
        with_events(|q| q.overwritten) - before,
        total - CAPACITY - 7
    );
    for id in total - CAPACITY..total {
        assert_next(id);
    }
    assert!(pop().is_none());
}

fn interrupts_enabled() -> bool {
    let status: usize;
    unsafe { asm!("csrr {}, sstatus", out(reg) status, options(nostack)) };
    status & sstatus::SIE != 0
}

#[test_case]
fn queue_masks_interrupts_and_restores_the_callers_state() {
    // No trap handler in this binary. Mask individual sources while testing SIE.
    let status: usize;
    let sources: usize;
    unsafe {
        asm!(
            "csrrw {sources}, sie, zero",
            "csrrsi {status}, sstatus, 2",
            sources = out(reg) sources,
            status = out(reg) status,
            options(nostack),
        );
    }

    with_events(|_| assert!(!interrupts_enabled()));
    push(event(1));
    assert!(interrupts_enabled());
    interrupts::without_interrupts(|| {
        push(event(2));
        assert!(!interrupts_enabled());
        assert_next(1);
        assert!(!interrupts_enabled());
    });
    assert_next(2);
    assert!(interrupts_enabled());

    unsafe {
        asm!("csrw sstatus, {}", "csrw sie, {}", in(reg) status, in(reg) sources, options(nostack));
    }
}

#[test_case]
fn early_logging_queues_formatted_records_without_a_console() {
    crate::klog::init();
    log::info!(target: "boot", "first");
    log::info!(target: "lemon_shark::filesystem", "opened inode {}", 7);
    assert_eq!(pop().unwrap().as_bytes(), b"[INFO  boot    ] first\n");
    assert_eq!(
        pop().unwrap().as_bytes(),
        b"[INFO  fs      ] opened inode 7\n"
    );
    assert!(pop().is_none());
}
