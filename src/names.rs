//! Localized display names for the Valiant. Install separately from shop access.
use crate::{
    policy, registered,
    shop_filter::under_script_lock,
    theft_rule::Registry,
    valiant_rule::{Owned, Serials},
};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use viper::{__private::rt, commands::Args, hooks, host::Mutex, Error, Game, Result, ScriptHandle};

const NAME: u64 = 0x987CB4E695EEC1BF;
pub(crate) const PRESET: u64 = 0x30781299D6C7DCAA;
const HAS_LABEL: u64 = 0x8BA6C1B45C849525;
const SYNC_BY_SERIAL: u64 = 0x9C2D28FB1F9C1F71;
const TYPE: u64 = 0x3F960D8D8DCAAD87;
const EXISTS: u64 = 0xCB9B2320262E3240;
const GET: u64 = 0x889D0264BB249D8D;
const SET: u64 = 0xAD59F6F01770B280;
const SERIAL_KEY: u32 = 1173273981;
const FIRST: u32 = 2110649197;
const SECOND: u32 = 1185678634;
static GARAGE: Mutex<Serials<64>> = Mutex::new(Serials::new());
static VALIANTS: Mutex<Serials<16>> = Mutex::new(Serials::new());
static LAST: Mutex<Option<Owned>> = Mutex::new(None);
static HAD_PLAYER: AtomicBool = AtomicBool::new(false);
// Zero until text is actually available. A script can read a car for
// delivery and store its nickname long before the player sits in it.
// The garage and HUD read the same full, localized model key. The game
// adds its own make on entry. No label text is rewritten by the mod.
static LABEL: AtomicU32 = AtomicU32::new(0);
static CHECK_LABEL: AtomicUsize = AtomicUsize::new(0);
static RECHECK_NAME: AtomicUsize = AtomicUsize::new(0);
const HANDLERS: [(u64, usize); 9] = [
    (NAME, 0x04A86E10),
    (TYPE, 0x03CDA590),
    (EXISTS, 0x03CDA370),
    (GET, 0x03CDA430),
    (SET, 0x03CDA220),
    (PRESET, 0x04A85680),
    (HAS_LABEL, 0x044BDC40),
    (0x4FC0409EFDA5E4E0, 0x03E8A5D0),
    (0x8494376A48A2BF5C, 0x03E89F00),
];
const CONVERT: usize = 0x019AC230;
static BASE: AtomicUsize = AtomicUsize::new(0);
static INSTALLED: Mutex<Option<[[u8; 5]; 5]>> = Mutex::new(None);
static RETRY: AtomicUsize = AtomicUsize::new(0);
static CURRENT: Mutex<Option<([u64; 2], u64)>> = Mutex::new(None);
static COPIES: AtomicU32 = AtomicU32::new(0);
static MATCHES: AtomicU32 = AtomicU32::new(0);
static RENAMED: AtomicU32 = AtomicU32::new(0);
static LIVE: AtomicU32 = AtomicU32::new(0);
static LAST_REPORT: AtomicUsize = AtomicUsize::new(0);

pub fn current(h: [u64; 2]) -> bool {
    CURRENT
        .lock()
        .is_some_and(|(car, until)| h == car && rt::sys::now_ms() < until)
}

unsafe extern "C" fn live_name(car: *const [u64; 2]) -> u32 {
    // The verified handler passes a pointer to a temporary 16-byte handle.
    let stock: unsafe extern "C" fn(*const [u64; 2]) -> u32 =
        unsafe { core::mem::transmute(BASE.load(Ordering::Acquire) + 0x04AAA8C0) };
    let original = unsafe { stock(car) };
    if car.is_null() {
        return original;
    }
    display(unsafe { car.read_unaligned() }, original)
}

pub(super) fn display(handle: [u64; 2], original: u32) -> u32 {
    let label = LABEL.load(Ordering::Acquire);
    if policy::live_label(original, true, label) == original {
        return original;
    }
    let matched = current(handle)
        || LAST.lock().is_some_and(|last| last.car == handle)
        || (original == policy::MODEL_NAME && crate::vehicle_api::valiant_at_entry(handle));
    let result = policy::live_label(original, matched, label);
    if result != original {
        LIVE.fetch_add(1, Ordering::Relaxed);
    }
    result
}

unsafe extern "C" fn vehicle_copy(source: *const u8, out: *mut *mut u8) -> u8 {
    // Both read commands use this same vehicle-only converter. It tests
    // type DD245B9C and allocates and fills the script copy before returning
    // true. Never retain a script pointer or call back into the engine here.
    let stock: unsafe extern "C" fn(*const u8, *mut *mut u8) -> u8 =
        unsafe { core::mem::transmute(BASE.load(Ordering::Acquire) + CONVERT) };
    let result = unsafe { stock(source, out) };
    unsafe { finish_copy(source, out, result) }
}

/// # Safety
/// On a successful read the converter must have supplied the initialized
/// transient vehicle object at *out. The inventory source is read-only.
pub(super) unsafe fn finish_copy(source: *const u8, out: *mut *mut u8, result: u8) -> u8 {
    if result == 0 || out.is_null() {
        return result;
    }
    let copy = unsafe { out.read_unaligned() };
    if source.is_null() || copy.is_null() || (copy as usize).abs_diff(source as usize) < 0x3c {
        return result;
    }
    // The converter initializes offsets 8..=0x38. Read the fields after
    // the managed header and write just the first word of a default nickname.
    let mut fields = unsafe { copy.add(0x14).cast::<[u32; 8]>().read_unaligned() };
    if decorate_copy(&mut fields) {
        unsafe { copy.add(0x18).cast::<u32>().write_unaligned(fields[1]) };
    }
    result
}

pub(super) fn decorate_copy(fields: &mut [u32; 8]) -> bool {
    COPIES.fetch_add(1, Ordering::Relaxed);
    if matches!(
        fields[7],
        0 | policy::VALIANT_PRESET | policy::REGISTERED_PRESET
    ) {
        GARAGE.lock().remember(fields[0]);
    }
    let known = policy::valid_serial(fields[0])
        && (fields[7] == policy::VALIANT_PRESET
            || (fields[2] == 0
                && policy::VALIANT_LABELS.contains(&fields[1])
                && policy::matches_row(fields[7], fields[0], fields[0])));
    if known {
        VALIANTS.lock().remember(fields[0]);
    }
    let observed = if VALIANTS.lock().contains(fields[0]) {
        fields[0]
    } else {
        0
    };
    if policy::matches_row(fields[7], fields[0], observed) {
        MATCHES.fetch_add(1, Ordering::Relaxed);
        if policy::label_copy(fields, observed, LABEL.load(Ordering::Acquire)) {
            RENAMED.fetch_add(1, Ordering::Relaxed);
            return true;
        }
    }
    false
}

fn sites() -> [hooks::CallSite; 5] {
    [
        hooks::CallSite {
            call_rva: 0x04A86E3E,
            original_rva: 0x04AAA8C0,
            replacement: live_name as *const _,
        },
        hooks::CallSite {
            call_rva: 0x03EA7D1C,
            original_rva: 0x019AC230,
            replacement: vehicle_copy as *const _,
        },
        hooks::CallSite {
            call_rva: 0x019ABD5B,
            original_rva: 0x019AC230,
            replacement: vehicle_copy as *const _,
        },
        hooks::CallSite {
            call_rva: 0x03EAAFD8,
            original_rva: 0x019AC230,
            replacement: vehicle_copy as *const _,
        },
        hooks::CallSite {
            call_rva: 0x03EAB7BC,
            original_rva: 0x019AC230,
            replacement: vehicle_copy as *const _,
        },
    ]
}
unsafe fn branches(base: usize) -> [[u8; 5]; 5] {
    sites().map(|s| unsafe { ((base + s.call_rva as usize) as *const [u8; 5]).read_unaligned() })
}

fn install(g: &Game) -> Result<()> {
    let base = hooks::game_base();
    if base == 0
        || HANDLERS
            .iter()
            .any(|&(id, rva)| g.command_handler(id) != Some(base + rva))
    {
        return Err(Error::Refused("Name commands differ on this build."));
    }
    let saved = under_script_lock(g, || unsafe {
        BASE.store(base, Ordering::Release);
        match hooks::redirect_with_tail_jumps(base, hooks::game_size(), &sites(), &[]) {
            Ok(hooks::HookStatus::Installed) => Ok(branches(base)),
            _ => Err(Error::Refused("Name queries unavailable or changed.")),
        }
    })??;
    *INSTALLED.lock() = Some(saved);
    viper::log!("PoliceRegistration: Valiant Tempesta display queries installed");
    Ok(())
}

pub fn unload(g: &Game) -> Result<()> {
    clear(g);
    let mut installed = INSTALLED.lock();
    let Some(ours) = *installed else {
        return Ok(());
    };
    let base = hooks::game_base();
    if base != 0
        && under_script_lock(g, || unsafe {
            branches(base) == ours
                && matches!(
                    hooks::restore_branch_sites(base, hooks::game_size(), &sites(), &[]),
                    Ok(5)
                )
        })?
    {
        *installed = None;
    }
    Ok(())
}

// Mirror the game's own signed-integer decorator reads. The vehicle
// script copies f10 and f14 to these keys when a garage car is delivered.
fn decor(g: &Game, h: ScriptHandle, key: u32) -> Option<u32> {
    let mut kind = Args::new();
    kind.u32(key).u32(3);
    let mut args = Args::new();
    args.handle(h).u32(key);
    // SAFETY: (hash, int type), then (vehicle, hash) -> bool / int.
    unsafe {
        if !g.call_by_hash(TYPE, &kind, 1)?.bool() {
            return None;
        }
        if !g.call_by_hash(EXISTS, &args, 1)?.bool() {
            return Some(0);
        }
        Some(g.call_by_hash(GET, &args, 1)?.u32())
    }
}

fn clear(g: &Game) {
    crate::traffic::reset(g);
    *CURRENT.lock() = None;
    *LAST.lock() = None;
    *GARAGE.lock() = Serials::new();
    *VALIANTS.lock() = Serials::new();
    LABEL.store(0, Ordering::Release);
    CHECK_LABEL.store(0, Ordering::Relaxed);
    RECHECK_NAME.store(0, Ordering::Relaxed);
    registered::reset();
}

pub(crate) fn same_serial(g: &Game, owned: Owned) -> bool {
    policy::valid_serial(owned.serial)
        && decor(g, ScriptHandle(owned.car), SERIAL_KEY) == Some(owned.serial)
}

fn lookup(g: &Game, serial: u32) -> Registry {
    if !policy::valid_serial(serial) {
        return Registry::NoSerial;
    }
    if GARAGE.lock().contains(serial) {
        return Registry::Owned;
    }
    if g.command_handler(SYNC_BY_SERIAL) != Some(hooks::game_base() + 0x04465620) {
        return Registry::Unknown;
    }
    // The delivery script resolves its vehicle serial to an inventory
    // GUID this way before reading the nickname. This is available even
    // when the phone has not opened yet. No inventory writes.
    let mut row = [0u64; 4];
    let mut args = Args::new();
    args.u32(serial).ptr(row.as_mut_ptr());
    // SAFETY: build 1.0.2.1 writes a GUID at 0, u64 at 16 and byte at 24.
    let Some(reply) = (unsafe { g.call_by_hash(SYNC_BY_SERIAL, &args, 1) }) else {
        return Registry::Unknown;
    };
    if reply.bool() && row[..2] != [0, 0] && row[..2] != [u64::MAX; 2] {
        GARAGE.lock().remember(serial);
        Registry::Owned
    } else {
        Registry::NotOwned
    }
}

/// Whether any vehicle is registered to the player. The only ownership test
/// in this mod: confirmed() below asks the same question for a Valiant.
pub(crate) fn registry(g: &Game, h: ScriptHandle) -> Registry {
    decor(g, h, SERIAL_KEY).map_or(Registry::Unknown, |serial| lookup(g, serial))
}

pub(crate) fn confirmed(g: &Game, owned: Owned) -> bool {
    owned.confirmed(lookup(g, owned.serial) == Registry::Owned)
}

fn choose_label(g: &Game, now: usize) {
    let supported = g.command_handler(HAS_LABEL) == Some(hooks::game_base() + 0x044BDC40);
    let found = policy::VALIANT_LABELS.map(|hash| {
        let mut args = Args::new();
        args.u32(hash);
        // SAFETY: DOES_TEXT_LABEL_EXIST(label hash) -> bool. Also check
        // actual text in case the language tables are still loading.
        supported
            && unsafe { g.call_by_hash(HAS_LABEL, &args, 1) }.is_some_and(|v| v.bool())
            && g.text(hash).is_some_and(|s| {
                let s = s.trim();
                !s.is_empty() && !s.eq_ignore_ascii_case("NULL") && !s.contains('~')
            })
    });
    let label = found
        .iter()
        .position(|&ok| ok)
        .map_or(0, |i| policy::VALIANT_LABELS[i]);
    let previous = LABEL.swap(label, Ordering::AcqRel);
    // Retry on foot too. A save reload or language change can discard text.
    CHECK_LABEL.store(
        now.saturating_add(if label == 0 { 500 } else { 3000 }),
        Ordering::Relaxed,
    );
    if label != previous {
        RECHECK_NAME.store(0, Ordering::Relaxed);
        viper::log!(
            "PoliceRegistration: localized Valiant labels={:?} phone={:08X} hud={:08X} before_drive={}",
            found, label, label, LAST.lock().is_none()
        );
    }
}

fn registered_name(g: &Game, h: ScriptHandle, quiet: bool) {
    let label = LABEL.load(Ordering::Acquire);
    if label == 0 {
        return;
    }
    let (Some(first), Some(second)) = (decor(g, h, FIRST), decor(g, h, SECOND)) else {
        if !quiet {
            viper::log!("PoliceRegistration: nickname fields unavailable");
        }
        return;
    };
    if !policy::assign_name(first, second, label) {
        if !quiet {
            viper::log!(
                "PoliceRegistration: kept registered name (Valiant={}, custom={})",
                first == label && second == 0,
                first != label || second != 0
            );
        }
        return;
    }
    let mut args = Args::new();
    args.handle(h).u32(FIRST).u32(label);
    // SAFETY: DECOR_SET_INT(vehicle, registered key, localized text label).
    let ok = unsafe { g.call_by_hash(SET, &args, 1) }.is_some_and(|v| v.bool())
        && decor(g, h, FIRST) == Some(label);
    viper::log!(
        "PoliceRegistration: registered Valiant name readback={} label={:08X}",
        ok,
        label
    );
}

fn detect(g: &Game, now: usize) -> Result<Option<(ScriptHandle, Option<Owned>)>> {
    let me = g.player()?;
    let Some(car) = me.vehicle()? else {
        return Ok(None);
    };
    let model = car.model()?.hash();
    if model != policy::TEMPESTA {
        return Ok(None);
    }
    let h = car.entity().handle()?;
    if h.0[0] == 0
        || car.driver()?.and_then(|d| d.entity().handle().ok()) != Some(me.entity().handle()?)
    {
        return Ok(None);
    }
    let mut args = Args::new();
    args.handle(h).bool(true);
    // SAFETY: GET_PREDEFINED_VEHICLE_HASH(handle, include original) -> hash.
    let preset = unsafe { g.call_by_hash(PRESET, &args, 1) }
        .map(|v| v.u32())
        .unwrap_or_default();
    let sound = crate::item(g, h, crate::EQUIPMENT[3]).unwrap_or_default();
    let trim = [0x2964C66A, 0x805D8F10].map(|slot| crate::item(g, h, slot).unwrap_or_default());
    let fresh = !current(h.0);
    // The slot lookup reads definitions at +304/+308. The SDK's
    // has_custom_item() tests a different, transient container at +290.
    let part = (fresh || trim != policy::VALIANT_TRIM || sound != policy::POLICE_SOUND)
        && car
            .custom_items()
            .is_ok_and(|items| items.iter().any(|i| i.hash == policy::VALIANT_PART));
    let serial = decor(g, h, SERIAL_KEY).unwrap_or_default();
    let target = Owned { car: h.0, serial };
    if !policy::is_valiant(model, preset, part, sound, trim)
        && !registered::returning_from_shop(target)
    {
        return Ok(None);
    }
    let allowed = policy::valid_serial(serial) && confirmed(g, target);
    if !allowed && sound == policy::POLICE_SOUND && trim == policy::VALIANT_TRIM {
        registered::remember_approach(g, target, now);
    }
    let previous = *LAST.lock();
    let newly_owned = allowed && previous != Some(target);
    if fresh || newly_owned {
        let mut a = Args::new();
        a.handle(h);
        // SAFETY: GET_VEHICLE_NAME_HASH(handle) -> text label.
        let name = unsafe { g.call_by_hash(NAME, &a, 1) }.map(|v| v.u32());
        viper::log!(
            "PoliceRegistration: Valiant preset={:08X} part={} trim={:08X?} label={:08X?} serial={} inventory={} registered={}",
            preset, part, trim, name, policy::valid_serial(serial), GARAGE.lock().contains(serial), allowed
        );
    }
    if allowed {
        VALIANTS.lock().remember(serial);
        *LAST.lock() = Some(target);
        let changed = fresh || newly_owned;
        if changed || now >= RECHECK_NAME.load(Ordering::Relaxed) {
            // A late garage delivery can finish copying its fields after
            // the first frame with a valid serial. Read again before writing.
            registered_name(g, h, !changed);
            RECHECK_NAME.store(
                now.saturating_add(if changed { 1500 } else { 5000 }),
                Ordering::Relaxed,
            );
        }
    }
    Ok(Some((h, allowed.then_some(target))))
}

pub fn monitor(g: &Game) {
    let now = rt::sys::now_ms() as usize;
    if !viper::host::cheats_allowed() {
        if HAD_PLAYER.swap(false, Ordering::AcqRel) {
            clear(g);
        }
        return;
    }
    // A script may be available well before the first drive. Wait just
    // one monitor tick for that context. Name hooks are optional and must
    // never block vehicle recognition or workshop access.
    if now >= CHECK_LABEL.load(Ordering::Relaxed) && !g.scripts().is_empty() {
        choose_label(g, now);
    }
    if INSTALLED.lock().is_none() && now >= RETRY.load(Ordering::Relaxed) && !g.scripts().is_empty()
    {
        if let Err(e) = install(g) {
            RETRY.store(now.saturating_add(3000), Ordering::Relaxed);
            viper::log!("PoliceRegistration: naming unavailable {:?}", e);
        }
    }
    if g.player().is_err() {
        if HAD_PLAYER.swap(false, Ordering::AcqRel) {
            clear(g);
        }
        return;
    }
    HAD_PLAYER.store(true, Ordering::Release);
    if g.cutscene_active() {
        *CURRENT.lock() = None;
        crate::traffic::monitor(g, None, now);
        return;
    }
    let seen = detect(g, now).ok().flatten();
    *CURRENT.lock() = seen.map(|(h, _)| (h.0, (now as u64).saturating_add(1000)));
    let owned = seen.and_then(|(_, car)| car);
    if owned.is_none() {
        // Keep the parked car's name when the player opens Scooter Bros
        // on foot. Only the exact live handle qualifies, never its model.
        let last = *LAST.lock();
        if let Some(car) = last {
            if g.vehicle_from_handle(ScriptHandle(car.car)).is_none() || !same_serial(g, car) {
                *LAST.lock() = None;
            }
        }
    }
    registered::monitor(g, owned, now);
    crate::traffic::monitor(g, owned, now);
    if now.saturating_sub(LAST_REPORT.load(Ordering::Relaxed)) >= 10000 {
        LAST_REPORT.store(now, Ordering::Relaxed);
        let copies = COPIES.swap(0, Ordering::Relaxed);
        let live = LIVE.swap(0, Ordering::Relaxed);
        if copies != 0 || live != 0 {
            viper::log!(
                "PoliceRegistration: display copies={} Valiant matches={} named={} live={}",
                copies,
                MATCHES.swap(0, Ordering::Relaxed),
                RENAMED.swap(0, Ordering::Relaxed),
                live
            );
        }
    }
}
