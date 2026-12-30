//! Only for tests. Once Windows' PDF reader has drawn a page, the ordinary way out of a program hangs
//! while Windows unloads it (see the end of `main`). Tests end inside Rust's test runner, so here the
//! program's own links to `exit` and `ExitProcess` are pointed at a function that ends it at once,
//! with the same exit code.

use std::ffi::{CStr, c_void};
use std::sync::Once;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut u8;
    fn VirtualProtect(at: *mut c_void, size: usize, protection: u32, old: *mut u32) -> i32;
}

unsafe extern "system" fn end(code: u32) -> ! {
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), code);
    }
    std::process::abort()
}

pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| assert!(unsafe { redirect() } > 0, "no exit function found to redirect"));
}

/// Walks the program's import table. Returns how many links were changed.
unsafe fn redirect() -> usize {
    const READ_WRITE: u32 = 4;
    let mut changed = 0;
    unsafe {
        let base = GetModuleHandleW(std::ptr::null());
        let number = |at: usize| base.add(at).cast::<u32>().read_unaligned() as usize;
        let header = number(0x3c);
        // The second data directory of a 64-bit program holds the imports, 20 bytes per library.
        let mut library = number(header + 24 + 112 + 8);
        while number(library + 12) != 0 {
            let (names, links) = (number(library), number(library + 16));
            for i in 0.. {
                let name = base.add(names + 8 * i).cast::<u64>().read();
                if name == 0 {
                    break;
                }
                let by_number = name >> 63 == 1;
                if by_number || !matches!(CStr::from_ptr(base.add(name as usize + 2).cast()).to_bytes(), b"exit" | b"ExitProcess") {
                    continue;
                }
                let link = base.add(links + 8 * i).cast::<usize>();
                let mut old = 0;
                if VirtualProtect(link.cast(), 8, READ_WRITE, &mut old) != 0 {
                    link.write(end as *const () as usize);
                    VirtualProtect(link.cast(), 8, old, &mut old);
                    changed += 1;
                }
            }
            library += 20;
        }
    }
    changed
}
