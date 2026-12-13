extern crate alloc;
use alloc::alloc::{Layout, alloc_zeroed, dealloc};
use core::ptr::NonNull;
use virtio_drivers::{BufferDirection, Hal, PAGE_SIZE, PhysAddr};

mod block;
mod console;

pub use block::{LockedBlockDevice, make_device};
pub use console::init_console;
pub(crate) use console::take_console;

// TODO(mt): we have virtual memory now. What do we need to change here.
/// Simple allocator for the device. This is very simple as we're not having
/// virtual memory yet so most functions don't do much.
pub(crate) struct DeviceAllocator;

unsafe impl Hal for DeviceAllocator {
    fn dma_alloc(pages: usize, _direction: BufferDirection) -> (PhysAddr, NonNull<u8>) {
        let layout = Layout::from_size_align(PAGE_SIZE * pages, PAGE_SIZE).unwrap();
        let ptr = unsafe { alloc_zeroed(layout) };

        let addr = ptr as u64;
        let start = NonNull::new(addr as _).unwrap();

        (addr, start)
    }

    unsafe fn dma_dealloc(paddr: PhysAddr, _vaddr: NonNull<u8>, pages: usize) -> i32 {
        let layout = Layout::from_size_align(PAGE_SIZE * pages, PAGE_SIZE).unwrap();
        unsafe { dealloc(paddr as *mut u8, layout) };
        0
    }

    unsafe fn mmio_phys_to_virt(paddr: PhysAddr, _size: usize) -> NonNull<u8> {
        NonNull::new(paddr as _).unwrap()
    }

    unsafe fn share(buffer: NonNull<[u8]>, _direction: BufferDirection) -> PhysAddr {
        buffer.as_ptr() as *mut u8 as u64
    }

    unsafe fn unshare(_paddr: PhysAddr, _buffer: NonNull<[u8]>, _direction: BufferDirection) {}
}
