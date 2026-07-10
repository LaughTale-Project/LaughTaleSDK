use std::ffi::c_void;

use crate::game;

#[cfg(windows)]
const MEM_COMMIT: u32 = 0x1000;
#[cfg(windows)]
const MEM_RESERVE: u32 = 0x2000;
#[cfg(windows)]
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
#[cfg(windows)]
const ALLOCATION_GRANULARITY: usize = 0x10000;
#[cfg(windows)]
const NEAR_ALLOC_SEARCH_RANGE: usize = 0x0800_0000;

#[cfg(windows)]
unsafe extern "system" {
    fn VirtualAlloc(
        address: *mut c_void,
        size: usize,
        allocation_type: u32,
        protect: u32,
    ) -> *mut c_void;
}

pub(crate) fn scan(pattern: &[u8], mask: &[u8]) -> Option<usize> {
    let context = game::context();
    let scan = context.scan_memory?;
    let address = unsafe {
        scan(
            context.host_context as *mut c_void,
            pattern.as_ptr(),
            mask.as_ptr(),
            pattern.len(),
        )
    };
    (address != 0).then_some(address)
}

pub(crate) fn read(address: usize, out: &mut [u8]) -> Result<(), String> {
    let context = game::context();
    let read = context
        .read_memory
        .ok_or_else(|| "host read_memory missing".to_string())?;
    let code = unsafe {
        read(
            context.host_context as *mut c_void,
            address,
            out.as_mut_ptr(),
            out.len(),
        )
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "read_memory failed address=0x{address:x} code={code}"
        ))
    }
}

pub(crate) fn write(address: usize, bytes: &[u8]) -> Result<(), String> {
    let context = game::context();
    let write = context
        .write_memory
        .ok_or_else(|| "host write_memory missing".to_string())?;
    let code = unsafe {
        write(
            context.host_context as *mut c_void,
            address,
            bytes.as_ptr(),
            bytes.len(),
        )
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "write_memory failed address=0x{address:x} code={code}"
        ))
    }
}

pub(crate) unsafe fn allocate_near_executable_block(hint: usize, len: usize) -> Option<usize> {
    #[cfg(windows)]
    {
        return unsafe { allocate_near(hint, len) }
            .or_else(|| unsafe { allocate_anywhere(len) })
            .map(|memory| memory as usize);
    }
    #[cfg(not(windows))]
    {
        let _ = (hint, len);
        None
    }
}

pub(crate) unsafe fn write_bytes(address: usize, bytes: &[u8]) {
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
}

#[cfg(windows)]
unsafe fn allocate_near(hint: usize, len: usize) -> Option<*mut c_void> {
    let center = align_down(hint, ALLOCATION_GRANULARITY);
    let mut distance = 0usize;
    while distance <= NEAR_ALLOC_SEARCH_RANGE {
        for address in candidate_addresses(center, distance) {
            let memory = unsafe {
                VirtualAlloc(
                    address as *mut c_void,
                    len,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE,
                )
            };
            if !memory.is_null() {
                return Some(memory);
            }
        }
        distance = distance.saturating_add(ALLOCATION_GRANULARITY);
    }
    None
}

#[cfg(windows)]
unsafe fn allocate_anywhere(len: usize) -> Option<*mut c_void> {
    let memory = unsafe {
        VirtualAlloc(
            std::ptr::null_mut(),
            len,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    };
    if memory.is_null() { None } else { Some(memory) }
}

#[cfg(windows)]
fn candidate_addresses(center: usize, distance: usize) -> [usize; 2] {
    [
        center.saturating_add(distance),
        center.saturating_sub(distance),
    ]
}

#[cfg(windows)]
fn align_down(value: usize, alignment: usize) -> usize {
    value & !(alignment - 1)
}
