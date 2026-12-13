use crate::{klog::ring_buffer::pop, virtio2::take_console};

mod log_event;
mod logger;
mod ring_buffer;
mod stack_string;

pub use logger::init;

// This function owns the `IOConsole` resource and is it's only writer. It takes the console out of
// the `Mutex` once the console is initialized. Since it owns the `IOConsole` we don't need a mutex
// to protect it.
pub fn console_writer() {
    let mut console = take_console();

    loop {
        if let Some(event) = pop() {
            // if this fails we can't do anything anyways
            let _ = console.send_bytes(event.as_bytes());
        }
    }
}
