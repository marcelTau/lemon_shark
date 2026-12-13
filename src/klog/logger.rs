use crate::klog::{log_event::LogEvent, ring_buffer::push, stack_string::StackString};
use core::fmt::Write;

fn module_prefix(target: &str) -> &str {
    const PREFIXES: &[(&str, &str)] = &[
        ("filesystem", "fs"),
        ("allocator", "alloc"),
        ("virtio", "virtio"),
        ("trap_handler", "trap"),
        ("interrupts", "irq"),
        ("device_tree", "dtb"),
        ("shell", "shell"),
        ("timer", "timer"),
        ("klog", "klog"),
        ("page_frame_allocator", "pfa"),
    ];

    let target = target.trim_start_matches("lemon_shark::");

    PREFIXES
        .iter()
        .find_map(|(prefix, label)| target.starts_with(prefix).then_some(*label))
        .unwrap_or(target)
}

struct KernelLogger;

impl log::Log for KernelLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let mut buf = StackString::new();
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

        let event = LogEvent::new(buf);

        push(event)
    }

    fn flush(&self) {}
}

pub fn init() {
    static KERNEL_LOGGER: KernelLogger = KernelLogger;
    log::set_logger(&KERNEL_LOGGER).expect("failed to set logger");
    log::set_max_level(log::LevelFilter::Debug);
}
