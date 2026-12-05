#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(lemon_shark::test_runner)]
#![reexport_test_harness_main = "test_main"]

use core::arch::global_asm;
use lemon_shark::klog;
use spin::Mutex;

global_asm!(
    ".section .text.boot",
    ".global _boot",
    "_boot:",
    "   la sp, _stack_top",
    "   call _start",
);

#[unsafe(no_mangle)]
pub extern "C" fn _start(_: usize, _: usize) -> ! {
    test_main();
    loop {}
}

#[derive(Clone, Copy)]
struct Capture {
    ready: bool,
    bytes: [u8; 512],
    len: usize,
}

impl Capture {
    const fn new(ready: bool) -> Self {
        Self {
            ready,
            bytes: [0; 512],
            len: 0,
        }
    }
}

static CAPTURE: Mutex<Capture> = Mutex::new(Capture::new(true));

fn capture_write(bytes: &[u8]) -> bool {
    let mut capture = CAPTURE.lock();
    let start = capture.len;
    if !capture.ready || bytes.len() > capture.bytes.len() - start {
        return false;
    }
    let end = start + bytes.len();
    capture.bytes[start..end].copy_from_slice(bytes);
    capture.len = end;
    true
}

fn assert_output(expected: &str) {
    // Release the lock before asserting because the panic handler also logs.
    let capture = *CAPTURE.lock();
    let output = core::str::from_utf8(&capture.bytes[..capture.len]).unwrap();
    assert_eq!(output, expected);
}

#[test_case]
fn readiness_flushes_early_records_and_subsequent_writes_are_direct() {
    let on_ready = klog::init_with_writer(capture_write);
    log::info!(target: "boot", "writer available");
    assert_output("[INFO  boot    ] writer available\n");

    *CAPTURE.lock() = Capture::new(false);
    log::info!(target: "boot", "first");
    log::info!(target: "boot", "second");
    assert_output("");

    CAPTURE.lock().ready = true;
    on_ready();
    assert_output("[INFO  boot    ] first\n[INFO  boot    ] second\n");

    log::info!(target: "lemon_shark::filesystem", "opened inode {}", 7);
    assert_output(
        "[INFO  boot    ] first\n[INFO  boot    ] second\n[INFO  fs      ] opened inode 7\n",
    );
}
