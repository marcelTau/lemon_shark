use core::str;

use crate::riscv;

// Buffers messages during logging while the `virtio console device` is not
// initialized.
struct EarlyBuffer {
    buf: [u8; 2048],
    len: usize,
}

impl EarlyBuffer {
    const fn new() -> Self {
        Self {
            buf: [0u8; 2048],
            len: 0,
        }
    }

    fn append(&mut self, bytes: &[u8]) {
        let len = bytes.len();

        if self.len + len > 2048 {
            return;
        }

        self.buf[self.len..self.len + len].copy_from_slice(bytes);
        self.len += len;
    }

    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

fn module_prefix(target: &str) -> &str {
    // Map Rust module paths to short, fixed-width labels.
    // The fallback strips the "lemon_shark::" crate prefix and uses whatever remains.
    if target.starts_with("lemon_shark::filesystem") || target.starts_with("filesystem") {
        "fs"
    } else if target.starts_with("lemon_shark::allocator") || target.starts_with("allocator") {
        "alloc"
    } else if target.starts_with("lemon_shark::virtio") || target.starts_with("virtio_drivers") {
        "virtio"
    } else if target.starts_with("lemon_shark::trap_handler") {
        "trap"
    } else if target.starts_with("lemon_shark::interrupts") {
        "irq"
    } else if target.starts_with("lemon_shark::device_tree") {
        "dtb"
    } else if target.starts_with("lemon_shark::shell") {
        "shell"
    } else if target.starts_with("lemon_shark::timer") {
        "timer"
    } else if target.starts_with("lemon_shark::klog") {
        "klog"
    } else if target.starts_with("lemon_shark::page_frame_allocator") {
        "pfa"
    } else {
        target.trim_start_matches("lemon_shark::")
    }
}

/// Simple fixed-capacity stack-allocated string for formatting log lines
/// without heap allocation.
struct StackString<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackString<N> {
    fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

impl<const N: usize> core::fmt::Write for StackString<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let remaining = N - self.len;
        let to_copy = s.len().min(remaining);
        self.buf[self.len..self.len + to_copy].copy_from_slice(&s.as_bytes()[..to_copy]);
        self.len += to_copy;
        Ok(())
    }
}

type WriterFunction = fn(&[u8]) -> bool;

enum OutputState {
    Buffering(EarlyBuffer),
    Live,
}

struct KernelLogger {
    // Boot installs the writer once. The 2 KiB early buffer is initialized
    // directly in static storage. Returning the whole logger by value from
    // the `call_once` closure previously overflowed the 16 KiB boot stack
    // in the debug build.
    writer: spin::Once<WriterFunction>,
    state: spin::Mutex<OutputState>,
}

impl KernelLogger {
    fn write(&self, bytes: &[u8]) -> bool {
        let writer = self
            .writer
            .get()
            .expect("writer installed before logger registration");
        writer(bytes)
    }

    /// Flushes buffered log messages once the output device is ready.
    fn flush_early_buffer(&self) {
        let mut state = self.state.lock();
        match &*state {
            OutputState::Buffering(buffer) => {
                let written = self.write(buffer.as_bytes());

                if !written {
                    panic!("Switched from buffered logging failed.");
                }
            }
            OutputState::Live => {
                panic!("Switch to live logging while live logging was already enabled.");
            }
        }

        *state = OutputState::Live;
    }
}

impl log::Log for KernelLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        use core::fmt::Write;
        let mut buf = StackString::<512>::new();
        let label = module_prefix(record.target());

        // ANSI color codes: yellow for WARN, red for ERROR, reset after level.
        let (pre, post) = match record.level() {
            log::Level::Error => ("\x1b[31m", "\x1b[0m"),
            log::Level::Warn => ("\x1b[33m", "\x1b[0m"),
            _ => ("", ""),
        };

        // Level is at most 5 chars (DEBUG). Label padded to 8 chars for alignment.
        let _ = writeln!(
            buf,
            "{}[{:<5} {:<8}] {}{}",
            pre,
            record.level(),
            label,
            record.args(),
            post,
        );

        let written = self.write(buf.as_bytes());

        if !written {
            match &mut *self.state.lock() {
                OutputState::Buffering(buffer) => buffer.append(buf.as_bytes()),
                OutputState::Live => riscv::asm::halt(),
            }
        }
    }

    fn flush(&self) {}
}

static KERNEL_LOGGER: KernelLogger = KernelLogger {
    writer: spin::Once::new(),
    state: spin::Mutex::new(OutputState::Buffering(EarlyBuffer::new())),
};

pub fn init_with_writer(writer: WriterFunction) -> impl FnOnce() {
    KERNEL_LOGGER.writer.call_once(|| writer);
    log::set_logger(&KERNEL_LOGGER).expect("failed to set logger");
    log::set_max_level(log::LevelFilter::Debug);

    || KERNEL_LOGGER.flush_early_buffer()
}
