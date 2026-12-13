use super::DeviceAllocator;
use crate::device_tree;
use core::ptr::NonNull;
use spin::{Mutex, Once};
use virtio_drivers::device::console::VirtIOConsole;
use virtio_drivers::transport::Transport;
use virtio_drivers::transport::mmio::{MmioError, MmioTransport, VirtIOHeader};

type IOConsole = VirtIOConsole<DeviceAllocator, MmioTransport<'static>>;

static CONSOLE: Once<Mutex<Option<IOConsole>>> = Once::new();

pub(crate) fn take_console() -> IOConsole {
    CONSOLE
        .get()
        .expect("Console not initialized")
        .lock()
        .take()
        .expect("Console already taken")
}

/// Initialise the VirtIO console device exposed by the device tree.
/// Must be called after the allocator is initialised.
pub fn init_console() {
    CONSOLE.call_once(|| Mutex::new(Some(init_console_once())));
}

fn init_console_once() -> IOConsole {
    use virtio_drivers::transport::DeviceType;

    // The exact DT resources preserve the fact that every candidate implements the VirtIO MMIO
    // register interface. Generic page-table MMIO ranges cannot provide that guarantee because
    // they are page-covered and may be merged with adjacent devices such as the UART.
    for region in device_tree::system_virtio_mmio_regions() {
        if region.start() % core::mem::align_of::<VirtIOHeader>() != 0 {
            log::warn!("Unaligned DT-declared VirtIO MMIO transport: {region:?}");
            continue;
        }

        let header = NonNull::new(region.start() as *mut VirtIOHeader)
            .expect("a VirtIO MMIO resource cannot start at the null address");

        // SAFETY: `region` is the exact `reg` resource of an enabled `virtio,mmio` DT node. It is
        // directly accessible during early boot and remains identity-mapped after paging is
        // enabled. This initialization path has exclusive access to each candidate, and a retained
        // transport is never probed again here.
        let transport = match unsafe { MmioTransport::new(header, region.size()) } {
            Ok(transport) => transport,
            // Device ID zero denotes an unused VirtIO MMIO transport slot. The driver crate also
            // uses this error for device IDs it does not yet recognize; neither is a console.
            Err(MmioError::InvalidDeviceID(_)) => continue,
            Err(error) => {
                log::warn!("Invalid DT-declared VirtIO MMIO transport at {region:?}: {error}");
                continue;
            }
        };

        if transport.device_type() == DeviceType::Console
            && let Ok(console) = VirtIOConsole::<DeviceAllocator, MmioTransport>::new(transport)
        {
            return console;
        }
    }

    panic!("Could not find console");
}
