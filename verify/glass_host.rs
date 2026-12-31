//! Single-threaded CPU emulation only. Build in .build, never load or ship
//! this image. The test maps the real stock collector and synthetic objects
//! at fixed virtual addresses. No OS calls, loader or actual game process.
#![no_std]
#![allow(dead_code)]
extern crate self as viper;
#[path = "../src/glass.rs"]
mod glass;
use core::sync::atomic::{AtomicUsize, Ordering};
static SITE: AtomicUsize = AtomicUsize::new(0);
const BASE: usize = 0x20000000;
struct Game;
type Result<T> = core::result::Result<T, ()>;
#[panic_handler]
fn abort(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}
macro_rules! log { ($($f:tt)*) => { let _ = format_args!($($f)*); }; }
pub(crate) use log;
mod tag_rule {
    pub const CIVILIAN: u32 = 0xc26db349;
}
mod __private {
    pub mod rt {
        pub mod engine {
            pub fn plausible(p: usize) -> bool {
                (0x1_0000..0x7fff_ffff_0000).contains(&p) && p & 7 == 0
            }
        }
    }
}
mod host {
    use core::cell::{RefCell, RefMut};
    pub struct Mutex<T>(RefCell<T>);
    // This image is only interpreted by one synthetic CPU.
    unsafe impl<T> Sync for Mutex<T> {}
    impl<T> Mutex<T> {
        pub const fn new(x: T) -> Self {
            Self(RefCell::new(x))
        }
        pub fn lock(&self) -> RefMut<'_, T> {
            self.0.borrow_mut()
        }
    }
}
mod shop_filter {
    pub fn under_script_lock<T>(_: &super::Game, f: impl FnOnce() -> T) -> super::Result<T> {
        Ok(f())
    }
}
mod hooks {
    use super::*;
    pub struct CallSite {
        pub call_rva: u32,
        pub original_rva: u32,
        pub replacement: *const (),
    }
    pub enum HookStatus {
        Installed,
    }
    pub fn game_base() -> usize {
        BASE
    }
    pub fn game_size() -> usize {
        0x0B06D000
    }
    pub unsafe fn redirect_with_tail_jumps(
        _: usize,
        _: usize,
        s: &[CallSite],
        _: &[()],
    ) -> Result<HookStatus> {
        if s.len() != 1
            || s[0].call_rva != 0x0377A528
            || s[0].original_rva != 0x0558DD90
            || vehicle_api::read::<5>(BASE + 0x0377A528) != Some([0xe8, 0x63, 0x38, 0xe1, 0x01])
        {
            return Err(());
        }
        SITE.store(s[0].replacement as usize, Ordering::Relaxed);
        Ok(HookStatus::Installed)
    }
    pub unsafe fn restore_branch_sites(
        _: usize,
        _: usize,
        _: &[CallSite],
        _: &[()],
    ) -> Result<usize> {
        SITE.store(0, Ordering::Relaxed);
        Ok(1)
    }
}
mod vehicle_api {
    use super::BASE;
    pub fn read<const N: usize>(addr: usize) -> Option<[u8; N]> {
        // Only the fixture object arena and the mapped gameplay image exist.
        if (0x10000000..=0x10040000 - N).contains(&addr)
            || (BASE..=BASE + 0x0B06D000 - N).contains(&addr)
        {
            Some(unsafe { (addr as *const [u8; N]).read_unaligned() })
        } else {
            None
        }
    }
    pub fn pointer(addr: usize) -> Option<usize> {
        read(addr).map(usize::from_le_bytes)
    }
    pub fn word(addr: usize) -> Option<u32> {
        read(addr).map(u32::from_le_bytes)
    }
    pub fn signatures(base: usize, code: &[(usize, &[u8])]) -> bool {
        code.iter().all(|&(at, bytes)| {
            bytes
                .iter()
                .enumerate()
                .all(|(i, &b)| read::<1>(base + at + i) == Some([b]))
        })
    }
}

#[no_mangle]
pub extern "C" fn select_car(id: u32, part: u32) -> usize {
    glass::watch(id, &[part]);
    SITE.load(Ordering::Relaxed)
}
#[no_mangle]
pub extern "C" fn clear_car() {
    glass::clear()
}
#[no_mangle]
pub extern "C" fn remove_mod() -> usize {
    let _ = glass::unload(&Game);
    SITE.load(Ordering::Relaxed)
}
