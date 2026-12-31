//! Offline story mode, 1.0.2.1. Change answers only during the selected
//! driver's shop approach. No writes to vehicle data or wanted state.
use crate::tag_rule::{near_euroform, near_shop, Access, Scope, Window};
pub use crate::tag_rule::{KEY, PROBE};
use crate::{
    shop,
    tag_rule::{identify, Profile, FLEET},
};
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use viper::{__private::rt, hooks, host::Mutex, Error, Game, Result, ScriptHandle};

pub const COMMAND: u64 = 0x1A15286F2D390FFA;
pub const KIT: u64 = 0xDE8970004F3DF5DE;
pub const LEVEL: u64 = 0xF6740262543ACD06;
pub const PURSUIT: u64 = 0xA2DB9D3C520E55C6;
pub const VARIANT: u64 = 0x3B68CCEB6494CEB8;
const HANDLERS: [(u64, usize); 5] = [
    (KIT, 0x04A829C0),
    (COMMAND, 0x04A80E20),
    (LEVEL, 0x03E885A0),
    (PURSUIT, 0x03E8C6C0),
    (VARIANT, 0x04A83D10),
];
static RETRY_AFTER: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: Mutex<Option<Access>> = Mutex::new(None);
static INSTALLED: Mutex<Option<[[u8; 5]; 5]>> = Mutex::new(None);
static BASE: AtomicUsize = AtomicUsize::new(0);
static INSPECTING: AtomicU32 = AtomicU32::new(0);
static PROBING: AtomicU32 = AtomicU32::new(0);

fn now() -> u64 {
    rt::sys::now_ms()
}
pub fn unfiltered<T>(f: impl FnOnce() -> T) -> T {
    // When VIper runs us on a game worker, keep the automatic detector
    // independent of that worker's current script context.
    INSPECTING.store(rt::sys::thread_id(), Ordering::Release);
    let result = f();
    INSPECTING.store(0, Ordering::Release);
    result
}
pub fn probe<T>(f: impl FnOnce() -> T) -> T {
    // Synchronous read-only command probes on the mod thread only.
    PROBING.store(rt::sys::thread_id(), Ordering::Release);
    let result = f();
    PROBING.store(0, Ordering::Release);
    result
}
fn answer<T: Copy>(original: T, f: impl FnOnce(&mut Access, u32, bool, u64) -> T) -> T {
    let mut guard = ACTIVE.lock();
    let Some(a) = guard.as_mut() else {
        return original;
    };
    let observer = INSPECTING.load(Ordering::Acquire);
    if observer != 0 && observer == rt::sys::thread_id() {
        return original;
    }
    let thread = PROBING.load(Ordering::Acquire);
    let probe = thread != 0 && thread == rt::sys::thread_id();
    if !probe && !a.scope.near {
        return original;
    }
    // SAFETY: this is a verified VIper game command callback. The SDK
    // returns the current script on the calling thread, if it has one.
    let caller = if probe {
        0
    } else {
        unsafe { rt::script::current() }.unwrap_or(0)
    };
    // A shop thread can request eligibility on the very frame it starts,
    // before the next 250 ms monitor pass. Resolve new callers immediately.
    if !probe && a.scope.needs_lookup(caller) {
        if let Some(t) = rt::script::threads().into_iter().find(|t| t.id == caller) {
            a.scope.record(t.id, t.name_hash);
        }
    }
    f(a, caller, probe, now())
}

// ABI verified at the five command handlers. Each redirect calls the
// original first. No command is dispatched while the ACTIVE lock is held.
unsafe extern "C" fn kit(car: *const [u64; 2]) -> u32 {
    let stock: unsafe extern "C" fn(*const [u64; 2]) -> u32 =
        unsafe { core::mem::transmute(original(0)) };
    let found = unsafe { stock(car) };
    if car.is_null() || found == 0 {
        return found;
    }
    let h = unsafe { car.read_unaligned() };
    answer(found, |a, s, p, n| a.kit(found, h, s, p, n))
}
unsafe extern "C" fn tag(car: *const [u64; 2], q: *const u8) -> u8 {
    let stock: unsafe extern "C" fn(*const [u64; 2], *const u8) -> u8 =
        unsafe { core::mem::transmute(original(1)) };
    let found = unsafe { stock(car, q) };
    if found == 0 {
        return found;
    }
    answer(found, |a, s, p, n| {
        // SAFETY: these are the arguments just read by the stock function.
        if unsafe { a.window.answer(found, car, q, n) } == 0 && a.allows(1, s, p, n) {
            0
        } else {
            found
        }
    })
}
unsafe extern "C" fn level(ped: usize) -> u32 {
    let stock: unsafe extern "C" fn(usize) -> u32 = unsafe { core::mem::transmute(original(2)) };
    let result = unsafe { stock(ped) };
    answer(result, |a, s, p, n| a.wanted(result, ped, s, p, n))
}
unsafe extern "C" fn pursuit(ped: usize, faction: u32, flag: u8) -> u8 {
    let stock: unsafe extern "C" fn(usize, u32, u8) -> u8 =
        unsafe { core::mem::transmute(original(3)) };
    let result = unsafe { stock(ped, faction, flag) };
    answer(result, |a, s, p, n| {
        a.pursuit(result, ped, (faction, flag), s, p, n)
    })
}

unsafe extern "C" fn observe_variant(kit: u32) -> u32 {
    // SAFETY: this command reads a single 32-bit kit hash and returns the
    // game's catalog item. Always return the original result verbatim.
    let stock: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute(original(4)) };
    let item = unsafe { stock(kit) };
    answer((), |a, s, p, n| a.observe_item(kit, item, s, p, n));
    item
}

fn sites() -> [hooks::CallSite; 5] {
    [
        hooks::CallSite {
            call_rva: 0x04A829EE,
            original_rva: 0x04AB3520,
            replacement: kit as *const _,
        },
        hooks::CallSite {
            call_rva: 0x04A80E52,
            original_rva: 0x0213D4D0,
            replacement: tag as *const _,
        },
        hooks::CallSite {
            call_rva: 0x03E885E4,
            original_rva: 0x0053C100,
            replacement: level as *const _,
        },
        hooks::CallSite {
            call_rva: 0x03E8C714,
            original_rva: 0x03E9F920,
            replacement: pursuit as *const _,
        },
        hooks::CallSite {
            call_rva: 0x04A83D33,
            original_rva: 0x0213C900,
            replacement: observe_variant as *const _,
        },
    ]
}
fn original(i: usize) -> usize {
    BASE.load(Ordering::Acquire) + sites()[i].original_rva as usize
}
unsafe fn branches(base: usize) -> [[u8; 5]; 5] {
    sites().map(|s| unsafe { ((base + s.call_rva as usize) as *const [u8; 5]).read_unaligned() })
}

// VIper serializes script commands during run_as. Keep the change inside that
// lock and decline if no live script can supply a context.
pub(crate) fn under_script_lock<T>(g: &Game, f: impl Fn() -> T) -> Result<T> {
    g.scripts()
        .into_iter()
        .find_map(|s| s.run_as(&f))
        .ok_or(Error::Refused(
            "No active game script. Try again in free roam.",
        ))
}

fn install(g: &Game) -> Result<()> {
    let base = hooks::game_base();
    if base == 0
        || HANDLERS
            .iter()
            .any(|&(cmd, rva)| g.command_handler(cmd) != Some(base + rva))
    {
        return Err(Error::Refused("Shop commands differ on this build."));
    }
    let mut installed = INSTALLED.lock();
    if let Some(ours) = *installed {
        if unsafe { branches(base) } != ours {
            return Err(Error::Refused("Shop commands changed. Restart the game."));
        }
        return Ok(());
    }
    // SAFETY: VIper verifies the mapped build and checks every call/target
    // before installing the group. The loader retains mod images on reload.
    let saved = under_script_lock(g, || unsafe {
        BASE.store(base, Ordering::Release);
        match hooks::redirect_with_tail_jumps(base, hooks::game_size(), &sites(), &[]) {
            Ok(hooks::HookStatus::Installed) => Ok(branches(base)),
            other => {
                viper::log!("PoliceRegistration: shop queries unavailable {:?}", other);
                Err(Error::Refused(
                    "Shop commands unavailable or already modified.",
                ))
            }
        }
    })??;
    *installed = Some(saved);
    Ok(())
}

pub fn unload(g: &Game) -> Result<()> {
    stop();
    let mut installed = INSTALLED.lock();
    let Some(ours) = *installed else {
        return Ok(());
    };
    let base = hooks::game_base();
    if base == 0 {
        return Ok(());
    }
    // SAFETY: only restore if every redirect is still ours.
    let restored = under_script_lock(g, || unsafe {
        branches(base) == ours
            && matches!(
                hooks::restore_branch_sites(base, hooks::game_size(), &sites(), &[]),
                Ok(5)
            )
    })?;
    if restored {
        *installed = None;
    }
    viper::log!("PoliceRegistration: restored shop commands={}", restored);
    Ok(())
}

pub fn stop() {
    let old = ACTIVE.lock().take();
    if let Some(a) = old {
        viper::log!(
            "PoliceRegistration: shop test ended. kit/tag/stars/pursuit={:?} other script IDs={:?} catalog={:08X?}",
            a.counts,
            a.other,a.catalog
        );
    }
}
#[derive(Clone, Copy)]
struct Approach {
    car: ScriptHandle,
    driver: ScriptHandle,
    ped: usize,
    profile: Profile,
    scope: Scope,
    euroform: bool,
}

// Check position before reading slots or enumerating scripts. No full vehicle
// inspection, mission release or tracker change on the automatic path.
fn approach(g: &Game) -> Result<Option<Approach>> {
    if !viper::host::cheats_allowed() || g.cutscene_active() {
        return Ok(None);
    }
    let me = g.player()?;
    let Some(car) = me.vehicle()? else {
        return Ok(None);
    };
    let pos = me.entity().position()?;
    let model = car.model()?.hash();
    let euroform = near_euroform(model, pos.x, pos.y, pos.z);
    if !euroform && !near_shop(pos.x, pos.y, pos.z) {
        return Ok(None);
    }
    if !FLEET.iter().any(|r| r.0 == model) {
        return Ok(None);
    }
    let driver = me.entity().handle()?;
    let Some(seated) = car.driver()? else {
        return Ok(None);
    };
    if driver.0[0] == 0 || seated.entity().handle()?.0 != driver.0 {
        return Ok(None);
    }
    let h = car.entity().handle()?;
    let Some(kit) = shop::fitted(g, h) else {
        return Ok(None);
    };
    let profile = identify(model, kit, 0, 0, 0).or_else(|| {
        if model == crate::policy::TEMPESTA
            && kit == crate::tag_rule::CIVILIAN
            && crate::names::current(h.0)
        {
            return Some(Profile {
                model,
                fitted: kit,
                civilian: kit,
            });
        }
        let sound = crate::item(g, h, crate::EQUIPMENT[3]).ok()?;
        let lights = crate::item(g, h, 0x2964C66A).ok()?;
        let livery = crate::item(g, h, 0x805D8F10).unwrap_or(0);
        identify(model, kit, sound, lights, livery)
    });
    let Some(profile) = profile else {
        return Ok(None);
    };
    let ped = rt::engine::entity_from_script_handle(driver.0);
    if ped == 0 || h.0[0] == 0 {
        return Ok(None);
    }
    let mut scope = Scope {
        near: true,
        euroform,
        checked: now(),
        ..Scope::default()
    };
    for s in g.scripts() {
        scope.record(s.id(), s.name_hash());
    }
    Ok(Some(Approach {
        car: h,
        driver,
        ped,
        profile,
        scope,
        euroform,
    }))
}

fn enable(g: &Game, x: Approach) -> Result<()> {
    install(g)?;
    let h = x.car;
    let profile = x.profile;
    let control = shop::tag(g, h, 0xBBE92A6F);
    *ACTIVE.lock() = Some(Access {
        window: Window {
            car: h.0,
            driver: x.driver.0,
            until: x.scope.checked.saturating_add(1000),
        },
        scope: Scope::default(),
        ped: x.ped,
        profile,
        counts: [0; 4],
        other: [0; 4],
        shop_seen: 0,
        catalog: Default::default(),
    });
    // The disabled scope admits only the mod's own synchronous read probes.
    if !shop::probe(g, h, x.driver, profile, control) {
        return Err(Error::Refused("Shop probe failed."));
    }
    if let Some(a) = ACTIVE.lock().as_mut() {
        a.scope = x.scope;
    }
    viper::log!("PoliceRegistration: automatic shop model={:016X} kit={:08X} -> {:08X} program 9866AF61 ids={:?} real stars={:?}",
        profile.model,profile.fitted,profile.civilian,x.scope.scripts,g.player().and_then(|p|p.wanted_level()).ok());
    if x.euroform {
        viper::log!(
            "PoliceRegistration: Euroform approach, tracker={:08X?}",
            crate::item(g, h, crate::TRACKER).ok()
        );
    } else {
        shop::request_respray(g, h)?;
    }
    Ok(())
}

pub fn monitor(g: &Game) {
    if now() < RETRY_AFTER.load(Ordering::Relaxed) as u64 {
        return;
    }
    let Ok(Some(x)) = unfiltered(|| approach(g)) else {
        stop();
        return;
    };
    let previous = *ACTIVE.lock();
    if let Some(a) = previous {
        if a.window.car == x.car.0
            && a.window.driver == x.driver.0
            && a.profile == x.profile
            && a.scope.euroform == x.euroform
            && a.ped == x.ped
        {
            if x.scope.scripts != a.scope.scripts {
                viper::log!(
                    "PoliceRegistration: shop program 9866AF61 ids={:?}",
                    x.scope.scripts
                );
            }
            if a.scope.checked / 5000 != x.scope.checked / 5000 {
                let scripts = g.scripts();
                let names = a.other.map(|id| {
                    scripts
                        .iter()
                        .find(|s| s.id() == id)
                        .map(|s| s.name_hash())
                        .unwrap_or(0)
                });
                viper::log!("PoliceRegistration: automatic kit/tag/stars/pursuit={:?} other programs={:08X?} catalog={:08X?}",a.counts,names,a.catalog);
            }
            if let Some(active) = ACTIVE.lock().as_mut() {
                if !x.scope.scripts.contains(&active.shop_seen) {
                    active.shop_seen = 0;
                }
                active.scope = x.scope;
                active.window.until = x.scope.checked.saturating_add(1000);
            }
            return;
        }
        stop();
    }
    if let Err(e) = enable(g, x) {
        stop();
        RETRY_AFTER.store(now().saturating_add(10000) as usize, Ordering::Relaxed);
        viper::log!("PoliceRegistration: automatic shop unavailable {:?}", e);
    }
}
