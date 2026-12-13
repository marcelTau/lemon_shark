use crate::{interrupts, klog::log_event::LogEvent};

struct LogEventsRingBuffer {
    items: [LogEvent; Self::RING_BUFFER_SIZE],

    /// position of first element (check if len == 0 as this is not valid then)
    start: usize,

    /// one past last element (insert here)
    end: usize,

    /// number of items in the ring buffer. Used to determine if it's empty.
    len: usize,

    /// number of overwritten entries. For diagnostic only.
    overwritten: usize,
}

impl LogEventsRingBuffer {
    const RING_BUFFER_SIZE: usize = 64;

    const fn new() -> Self {
        Self {
            items: [LogEvent::EMPTY; Self::RING_BUFFER_SIZE],
            start: 0,
            end: 0,
            len: 0,
            overwritten: 0,
        }
    }

    fn push(&mut self, event: LogEvent) {
        if self.len == Self::RING_BUFFER_SIZE {
            self.overwritten = self.overwritten.saturating_add(1);
            self.start = (self.start + 1) % Self::RING_BUFFER_SIZE;
        } else {
            self.len += 1;
        }

        self.items[self.end] = event;
        self.end = (self.end + 1) % Self::RING_BUFFER_SIZE;
    }

    fn pop(&mut self) -> Option<LogEvent> {
        if self.len == 0 {
            return None;
        }

        let value = self.items[self.start].clone();

        self.start = (self.start + 1) % Self::RING_BUFFER_SIZE;
        self.len -= 1;

        Some(value)
    }
}

/// A timer trap can log on the same hart. Mask interrupts before locking and
/// drop the guard before restoring SIE. Keep formatting and I/O outside.
fn with_events<R>(f: impl FnOnce(&mut LogEventsRingBuffer) -> R) -> R {
    static LOG_EVENTS: spin::Mutex<LogEventsRingBuffer> =
        spin::Mutex::new(LogEventsRingBuffer::new());

    interrupts::without_interrupts(|| f(&mut LOG_EVENTS.lock()))
}

pub(super) fn pop() -> Option<LogEvent> {
    with_events(LogEventsRingBuffer::pop)
}

pub(super) fn push(event: LogEvent) {
    with_events(|events| events.push(event));
}

#[cfg(test)]
mod tests;
