use super::DeviceAllocator;
use crate::device_tree;
use crate::filesystem::BlockIndex;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, Ordering};
use virtio_drivers::device::blk::VirtIOBlk;
use virtio_drivers::transport::mmio::{MmioTransport, VirtIOHeader};

static BLOCK_DEVICE_CLAIMED: AtomicBool = AtomicBool::new(false);

pub struct LockedBlockDevice<'a> {
    disk: VirtIOBlk<DeviceAllocator, MmioTransport<'a>>,
}

impl LockedBlockDevice<'_> {
    fn new() -> Self {
        let region = device_tree::block_device_region();
        assert_eq!(
            region.start() % core::mem::align_of::<VirtIOHeader>(),
            0,
            "unaligned VirtIO block-device MMIO resource: {region:?}",
        );
        let header = NonNull::new(region.start() as *mut VirtIOHeader)
            .expect("a VirtIO MMIO resource cannot start at the null address");

        // SAFETY: `region` is the exact resource of the block transport discovered from an enabled
        // `virtio,mmio` DT node. It remains identity-mapped for the lifetime of the device, and no
        // other live transport or raw MMIO access aliases this register window.
        let transport = unsafe { MmioTransport::new(header, region.size()) }
            .unwrap_or_else(|e| panic!("Error creating VirtIO MMIO transport: {e}"));

        Self {
            disk: VirtIOBlk::<DeviceAllocator, MmioTransport>::new(transport).unwrap(),
        }
    }

    pub(crate) fn read_block(&mut self, block_idx: BlockIndex, buf: &mut [u8]) {
        self.disk
            .read_blocks(block_idx.inner() as usize, buf)
            .unwrap();
    }

    pub(crate) fn write_block(&mut self, block_idx: BlockIndex, data: &[u8]) {
        self.disk
            .write_blocks(block_idx.inner() as usize, data)
            .unwrap();
    }

    pub(crate) fn total_blocks(&mut self) -> usize {
        self.disk.capacity() as usize
    }
}

pub fn make_device() -> LockedBlockDevice<'static> {
    assert!(
        !BLOCK_DEVICE_CLAIMED.swap(true, Ordering::AcqRel),
        "the VirtIO block device has already been claimed",
    );
    LockedBlockDevice::new()
}
